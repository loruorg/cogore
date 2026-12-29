import { spawn } from "node:child_process";

/** Start only the fixed local pack origin. Each test owns and stops this process. */
export async function pathPackOrigin(origin: string, site: string) {
  const pack = new URL(origin),
    page = new URL(site);
  for (const url of [pack, page]) {
    if (
      url.protocol !== "http:" ||
      !["localhost", "127.0.0.1"].includes(url.hostname) ||
      !url.port ||
      url.username ||
      url.password ||
      url.pathname !== "/" ||
      url.search ||
      url.hash
    )
      throw new Error("The Path origin must be an explicit local HTTP origin.");
  }
  if (pack.origin === page.origin) throw new Error("The two Path origins must differ.");
  const child = spawn(process.execPath, ["tests/e2e/support/share-frontdoor.mjs"], {
    env: {
      ...process.env,
      TEST_SHARE_PORT: pack.port,
      TEST_SITE_URL: page.origin,
      TEST_API_URL: "http://localhost:8081",
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let stopped = false;
  const closed = new Promise<void>((resolve) => child.once("close", () => resolve()));
  const stop = async () => {
    if (stopped) return;
    stopped = true;
    if (child.exitCode === null && child.signalCode === null) child.kill("SIGTERM");
    const timer = setTimeout(() => child.kill("SIGKILL"), 5000);
    try {
      await closed;
    } finally {
      clearTimeout(timer);
    }
  };
  try {
    await new Promise<void>((resolve, reject) => {
      const timer = setTimeout(
        () => reject(new Error("The fixed Path pack origin did not start.")),
        10_000,
      );
      let output = "";
      child.stdout.on("data", (chunk) => {
        output += String(chunk);
        if (output.includes(`Local share origin is ready on ${pack.port}.`)) {
          clearTimeout(timer);
          resolve();
        }
      });
      child.stderr.resume();
      child.once("error", (error) => {
        clearTimeout(timer);
        reject(error);
      });
      child.once("exit", () => {
        clearTimeout(timer);
        reject(new Error("The fixed Path pack origin stopped before use."));
      });
    });
    return { url: pack.origin, stop };
  } catch (error) {
    await stop();
    throw error;
  }
}
