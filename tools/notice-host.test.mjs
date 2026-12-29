// These are local process/protocol tests, not proof of the real product API.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { cleanupAll, runNoticeBuild, startNoticeHost } from "../tests/e2e/support/notice-host.mjs";

const directory = await mkdtemp(path.resolve(".local/notice-host-tests-"));
const script = path.join(directory, "host.mjs");
await writeFile(
  script,
  `
import { createInterface } from 'node:readline';
const mode=process.env.NOTICE_PROCESS_MODE;
const database='cogore_notice_e2e_11111111111111111111111111111111';
const emit=value=>process.stdout.write(JSON.stringify(value)+'\\n');
if(mode==='port') { process.stderr.write('EADDRINUSE\\n'); process.exit(1); }
emit({allocated:true,database});
if(mode==='invalid') process.stdout.write('invalid-json\\n');
else if(mode!=='timeout') emit({ready:true,database,now:1});
let stopped=false;
function close(){
 if(stopped)return; stopped=true;
 const failures=mode==='cleanup'?['injected namespace failure']:[];
 process.stdout.write(JSON.stringify({stopped:true,database,databaseRemoved:true,namespaceRemoved:mode!=='cleanup',failures})+'\\n',()=>process.exit(failures.length?1:0));
}
const input=createInterface({input:process.stdin});
input.on('line',line=>{
 const request=JSON.parse(line);
 if(request.command.type==='stop')return close();
 if(mode==='hang')return;
 setTimeout(()=>emit({id:mode==='wrong-id'?request.id+1:request.id,value:{worked:true}}),20);
});
input.on('close',close);process.on('SIGTERM',close);
`,
);
let sequence = 0;
const options = (mode = "ready", extra = {}) => ({
  binary: process.execPath,
  args: [script],
  env: { PATH: process.env.PATH, NOTICE_PROCESS_MODE: mode, TEST_API_URL: "http://localhost:8081" },
  log: path.join(directory, `${++sequence}-${mode}.log`),
  readyCheck: async () => {},
  readyTimeout: 5000,
  commandTimeout: 500,
  exitTimeout: 1000,
  ...extra,
});

test("owned host sends one command and verifies exact cleanup on stop, EOF and signal", async () => {
  for (const mode of ["stop", "eof", "signal"]) {
    const host = await startNoticeHost(options());
    assert.deepEqual(await host.send({ type: "step", kind: "notice.current.refresh" }), {
      worked: true,
    });
    const closed = await host.close(mode);
    assert.equal(closed.code, 0);
    assert.equal(closed.cleanup.databaseRemoved, true);
    assert.equal(closed.cleanup.namespaceRemoved, true);
    assert.equal(closed.commands.length, 1);
    assert.equal(await host.close(), closed);
  }
});
test("readiness timeout and malformed response still wait for owned cleanup", async () => {
  for (const mode of ["timeout", "invalid"]) {
    const value = options(mode, { readyTimeout: mode === "timeout" ? 100 : 5000 });
    await assert.rejects(startNoticeHost(value), mode === "timeout" ? /timed out/u : /JSON/u);
    const log = await readFile(value.log, "utf8");
    assert.match(log, /"databaseRemoved":true/u);
    assert.match(log, /"namespaceRemoved":true/u);
  }
});
test("occupied port startup fails without inventing owned database state", async () => {
  const value = options("port");
  await assert.rejects(startNoticeHost(value), /closed/u);
  const log = await readFile(value.log, "utf8");
  assert.match(log, /EADDRINUSE/u);
  assert.doesNotMatch(log, /allocated/u);
});
test("a failed readyz probe closes the real child protocol before it rejects", async () => {
  const value = options("ready", {
    readyCheck: async () => {
      throw Error("readyz failed");
    },
  });
  await assert.rejects(startNoticeHost(value), /readyz failed/u);
  assert.match(await readFile(value.log, "utf8"), /"databaseRemoved":true/u);
});
test("commands cannot overlap and wrong replies fail closed with cleanup", async () => {
  const host = await startNoticeHost(options());
  const active = host.send({ type: "inspect", owners: [] });
  await assert.rejects(host.send({ type: "inspect", owners: [] }), /Only one/u);
  await active;
  await host.close();
  const bad = await startNoticeHost(options("wrong-id"));
  await assert.rejects(bad.send({ type: "inspect", owners: [] }), /Unexpected/u);
  await assert.rejects(bad.close(), /Unexpected/u);
});
test("command timeout and external abort close the owned process", async () => {
  const value = options("hang", { commandTimeout: 50 });
  const host = await startNoticeHost(value);
  await assert.rejects(host.send({ type: "inspect", owners: [] }), /timed out/u);
  await assert.rejects(host.close(), /timed out/u);
  assert.match(await readFile(value.log, "utf8"), /"namespaceRemoved":true/u);
  const controller = new AbortController();
  const other = await startNoticeHost(options("ready", { signal: controller.signal }));
  controller.abort(Error("local abort"));
  await other.close();
});
test("failed cleanup is a failure even if the child reports one resource removed", async () => {
  const host = await startNoticeHost(options("cleanup"));
  await assert.rejects(host.close(), /complete private cleanup/u);
});
test("one failed cleanup action does not skip any later owned resource", async () => {
  const calls = [];
  await assert.rejects(
    cleanupAll([
      [
        "host",
        async () => {
          calls.push("host");
          throw Error("host failure");
        },
      ],
      [
        "browser",
        async () => {
          calls.push("browser");
        },
      ],
      [
        "frontdoor",
        async () => {
          calls.push("frontdoor");
          throw Error("frontdoor failure");
        },
      ],
    ]),
    /host failure.*frontdoor failure/u,
  );
  assert.deepEqual(calls, ["host", "browser", "frontdoor"]);
});

test("build log errors prevent process start and command errors close the log", async () => {
  const log = path.join(directory, "build-existing.log");
  const marker = path.join(directory, "must-not-start");
  await writeFile(log, "preserved");
  await assert.rejects(
    runNoticeBuild({
      file: process.execPath,
      args: ["-e", `require('node:fs').writeFileSync(${JSON.stringify(marker)},'started')`],
      env: { PATH: process.env.PATH },
      log,
    }),
    /EEXIST/u,
  );
  assert.equal(await readFile(log, "utf8"), "preserved");
  await assert.rejects(readFile(marker), /ENOENT/u);
  await assert.rejects(
    runNoticeBuild({
      file: path.join(directory, "missing-command"),
      args: [],
      env: { PATH: process.env.PATH },
      log: path.join(directory, "build-missing.log"),
    }),
    /ENOENT/u,
  );
  await assert.rejects(
    runNoticeBuild({
      file: process.execPath,
      args: ["-e", "process.exit(7)"],
      env: { PATH: process.env.PATH },
      log: path.join(directory, "build-failed.log"),
    }),
    /exit 7/u,
  );
});

async function until(check) {
  const deadline = Date.now() + 5000;
  while (!(await check())) {
    if (Date.now() >= deadline) throw Error("The owned process did not reach its checked state.");
    await new Promise((resolve) => setTimeout(resolve, 10));
  }
}
test("build SIGINT and SIGTERM stop the owned process group before rejection", async () => {
  const build = path.join(directory, "build.mjs");
  await writeFile(
    build,
    `
import {spawn} from 'node:child_process';
import {writeFileSync} from 'node:fs';
if(process.env.IGNORE_TERM==='true') process.on('SIGTERM',()=>{});
const leaf=spawn(process.execPath,['-e',"process.on('SIGTERM',()=>{});require('node:fs').writeFileSync(process.env.LEAF_READY,'ready');setInterval(()=>{},1000)"],{stdio:'ignore'});
writeFileSync(process.env.PID_FILE,JSON.stringify([process.pid,leaf.pid]));
setInterval(()=>{},1000);
`,
  );
  const wrapper = path.join(directory, "build-wrapper.mjs");
  const helper = new URL("../tests/e2e/support/notice-host.mjs", import.meta.url).href;
  await writeFile(
    wrapper,
    `
import {runNoticeBuild} from ${JSON.stringify(helper)};
try { await runNoticeBuild({file:process.execPath,args:[${JSON.stringify(build)}],env:process.env,log:process.env.BUILD_LOG,stopTimeout:100}); }
catch(error) { process.stderr.write(error.message);process.exitCode=1; }
`,
  );
  for (const [signal, ignore] of [
    ["SIGINT", "true"],
    ["SIGTERM", "true"],
    ["SIGINT", "false"],
    ["SIGTERM", "false"],
  ]) {
    const file = path.join(directory, `build-${signal}-${ignore}-pids.json`);
    const ready = path.join(directory, `build-${signal}-${ignore}-leaf-ready`);
    const child = spawn(process.execPath, [wrapper], {
      env: {
        PATH: process.env.PATH,
        PID_FILE: file,
        IGNORE_TERM: ignore,
        LEAF_READY: ready,
        BUILD_LOG: path.join(directory, `build-${signal}-${ignore}.log`),
      },
      stdio: ["ignore", "pipe", "pipe"],
    });
    let error = "";
    child.stderr.on("data", (bytes) => {
      error += bytes.toString();
    });
    const exited = new Promise((resolve, reject) => {
      child.once("error", reject);
      child.once("close", resolve);
    });
    await until(async () => Boolean(await readFile(file).catch(() => null)));
    const pids = JSON.parse(await readFile(file, "utf8"));
    await until(async () => Boolean(await readFile(ready).catch(() => null)));
    child.kill(signal);
    assert.equal(await exited, 1);
    assert.equal(error, `The notice build was interrupted by ${signal}.`);
    await until(() =>
      pids.every((pid) => {
        try {
          process.kill(pid, 0);
          return false;
        } catch (caught) {
          if (caught.code !== "ESRCH") throw caught;
          return true;
        }
      }),
    );
  }
});
