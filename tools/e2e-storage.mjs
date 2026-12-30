import { createHash, createHmac } from "node:crypto";

import { testStorage } from "./e2e-origins.mjs";

const storage = testStorage(process.env);
const endpoint = new URL(storage.TEST_S3_ENDPOINT);
if (
  !["127.0.0.1", "localhost"].includes(endpoint.hostname) ||
  endpoint.protocol !== "http:" ||
  endpoint.username ||
  endpoint.password ||
  endpoint.search ||
  endpoint.hash ||
  endpoint.pathname !== "/"
)
  throw Error("E2E storage must use a bare local HTTP endpoint.");
const access = storage.TEST_S3_ACCESS_KEY_ID;
const secret = storage.TEST_S3_SECRET_ACCESS_KEY;
// The app signs for the region "auto" (R2 style, crates/common/src/storage.rs), and the
// local S3 service checks the region, so this setup signs the same way.
const region = "auto";
const hash = (data) => createHash("sha256").update(data).digest("hex");
const mac = (key, data) => createHmac("sha256", key).update(data).digest();
async function request(method, resource, query = "", body = "") {
  const stamp = new Date().toISOString().replace(/[-:]|\.\d{3}/g, ""),
    day = stamp.slice(0, 8);
  const payload = hash(body),
    scope = `${day}/${region}/s3/aws4_request`;
  const headers = `host:${endpoint.host}\nx-amz-content-sha256:${payload}\nx-amz-date:${stamp}\n`;
  const names = "host;x-amz-content-sha256;x-amz-date";
  const canonical = `${method}\n${resource}\n${query}\n${headers}\n${names}\n${payload}`;
  const signing = mac(mac(mac(mac(`AWS4${secret}`, day), region), "s3"), "aws4_request");
  const signature = mac(
    signing,
    `AWS4-HMAC-SHA256\n${stamp}\n${scope}\n${hash(canonical)}`,
  ).toString("hex");
  return fetch(new URL(`${resource}${query ? `?${query}` : ""}`, endpoint), {
    method,
    headers: {
      "x-amz-content-sha256": payload,
      "x-amz-date": stamp,
      Authorization: `AWS4-HMAC-SHA256 Credential=${access}/${scope}, SignedHeaders=${names}, Signature=${signature}`,
    },
    ...(body ? { body } : {}),
    redirect: "error",
  });
}
let ready = false;
for (let i = 0; i < 100; i++) {
  try {
    // A signed bucket list answers 200 when the local S3 service is ready.
    ready = (await request("GET", "/")).ok;
  } catch {}
  if (ready) break;
  await new Promise((resolve) => setTimeout(resolve, 300));
}
if (!ready) throw Error("Local S3 did not become ready.");
// A region other than us-east-1 needs its name in the bucket request.
const location = `<CreateBucketConfiguration xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><LocationConstraint>${region}</LocationConstraint></CreateBucketConfiguration>`;
for (const bucket of ["cogore-private", "cogore-public"]) {
  const response = await request("PUT", `/${bucket}`, "", location);
  if (
    !response.ok &&
    !(response.status === 409 && (await response.text()).includes("BucketAlreadyOwnedByYou"))
  )
    throw Error(`Local bucket setup failed: ${response.status}`);
}
const policy = JSON.stringify({
  Version: "2012-10-17",
  Statement: [
    {
      Effect: "Allow",
      Principal: { AWS: ["*"] },
      Action: ["s3:GetObject"],
      Resource: ["arn:aws:s3:::cogore-public/*"],
    },
  ],
});
const publicPolicy = await request("PUT", "/cogore-public", "policy=", policy);
if (!publicPolicy.ok) throw Error(`Local public bucket policy failed: ${publicPolicy.status}`);
const privatePolicy = await request("DELETE", "/cogore-private", "policy=");
if (!privatePolicy.ok)
  throw Error(`Local private bucket policy removal failed: ${privatePolicy.status}`);
// Browser reads need GET only. No anonymous writes, listing, or private access.
// The local S3 service sets CORS for every origin (docker-compose.dev.yml, --cors-allow-origin).
// Test the existing GET behavior; do not widen its server configuration.
for (const bucket of ["cogore-public", "cogore-private"]) {
  const path = `/${bucket}/e2e-read-proof.txt`;
  const saved = await request("PUT", path, "", "local storage proof");
  if (!saved.ok) throw Error("The local storage proof could not be written.");
  const read = await fetch(new URL(path, endpoint), {
    redirect: "error",
    headers: { Origin: "http://localhost:4345" },
  });
  if (
    bucket === "cogore-public" &&
    !["*", "http://localhost:4345"].includes(read.headers.get("access-control-allow-origin"))
  )
    throw Error("Local public image GET does not permit the browser origin.");
  if (bucket === "cogore-public" ? !read.ok : read.status !== 403)
    throw Error(`Local ${bucket} access boundary failed: ${read.status}`);
  const removed = await request("DELETE", path);
  if (!removed.ok) throw Error("The local storage proof could not be removed.");
}
console.log("Local buckets ready: public GET only; private reads denied.");
