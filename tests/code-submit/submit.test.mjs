// Tests for the code practice upload scripts (apps/web/public/code/submit.sh and submit.ps1).
// Each case makes a project folder, runs the script against a local HTTP stub and checks the
// JSON body. submit.sh runs under every POSIX shell that is present (sh, dash, bash, busybox).
// submit.ps1 runs where PowerShell 5.1 (powershell) or 7 (pwsh) is present.
// Run: node --test tests/code-submit/submit.test.mjs
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import path from "node:path";
import { after, before, describe, test } from "node:test";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const shScript = path.join(root, "apps/web/public/code/submit.sh");
const psScript = path.join(root, "apps/web/public/code/submit.ps1");
const windows = process.platform === "win32";
const session = "0b6f3c8e-5a2d-4c71-9E3F-2a1b4c5d6e7f";
const token = `${"Zx9_-".repeat(8)}abc`;
// 2100 characters: 1500 two-byte and 600 four-byte (two UTF-16 units each).
const longNotes = "\u00e9".repeat(1500) + "\u{1F600}".repeat(600);

// Quotes, backslashes, control characters, 2, 3 and 4 byte UTF-8, and no newline at the end.
const tricky =
  'say "hi" \\ C:\\temp\\new\ttab\r\nCRLF line\n\u0001\u001f\u007f caf\u00e9 \u4e2d\u6587 \u{1F600} \u2028 </script>\n\u2014 end';

function has(command) {
  const probe = windows
    ? spawnSync("where", [command], { stdio: "ignore" })
    : spawnSync("sh", ["-c", `command -v ${command}`], { stdio: "ignore" });
  return probe.status === 0;
}

const work = mkdtempSync(path.join(tmpdir(), "cogore-submit-test-"));

function busyboxPath() {
  const dir = path.join(work, "busybox-bin");
  mkdirSync(dir, { recursive: true });
  const busybox = spawnSync("sh", ["-c", "command -v busybox"], { encoding: "utf8" }).stdout.trim();
  for (const applet of "awk od sed sort tr wc grep cut find mktemp head cat rm".split(" "))
    symlinkSync(busybox, path.join(dir, applet));
  return `${dir}${path.delimiter}${process.env.PATH}`;
}

const shells = [];
const gitSh = "C:\\Program Files\\Git\\bin\\sh.exe";
if (windows && existsSync(gitSh)) shells.push({ name: "git sh", command: gitSh, args: [] });
if (!windows) {
  shells.push({ name: "sh", command: "sh", args: [] });
  if (has("dash")) shells.push({ name: "dash", command: "dash", args: [] });
  if (has("bash")) shells.push({ name: "bash --posix", command: "bash", args: ["--posix"] });
  if (has("busybox"))
    shells.push({
      name: "busybox",
      command: "busybox",
      args: ["sh"],
      env: { PATH: busyboxPath() },
    });
}
const powershells = [];
if (windows && has("powershell")) powershells.push("powershell");
if (has("pwsh")) powershells.push("pwsh");

function startStub() {
  const stub = { requests: [], reply: { status: 200, body: { status: "received" } } };
  const server = createServer((req, res) => {
    const chunks = [];
    req.on("data", (chunk) => chunks.push(chunk));
    req.on("end", () => {
      if (req.method === "GET" && req.url.startsWith("/code/submit.")) {
        // The CDN may send a script with no charset. Test the worst case.
        res.writeHead(200, { "content-type": "application/octet-stream" });
        res.end(readFileSync(req.url.endsWith(".ps1") ? psScript : shScript));
        return;
      }
      const body = Buffer.concat(chunks).toString("utf8");
      stub.requests.push({ method: req.method, url: req.url, headers: req.headers, body });
      res.writeHead(stub.reply.status, { "content-type": "application/json" });
      res.end(JSON.stringify(stub.reply.body));
    });
  });
  return new Promise((resolve) => {
    server.listen(0, "127.0.0.1", () => {
      stub.base = `http://127.0.0.1:${server.address().port}`;
      stub.close = () => new Promise((done) => server.close(done));
      resolve(stub);
    });
  });
}

function exec(command, args, { cwd, input = "", env = {} }) {
  return new Promise((resolve) => {
    // detached: a new session with no controlling terminal, so the script reads stdin.
    const child = spawn(command, args, {
      cwd,
      env: { ...process.env, ...env },
      detached: !windows,
      stdio: ["pipe", "pipe", "pipe"],
    });
    let out = "";
    child.stdout.on("data", (data) => {
      out += data;
    });
    child.stderr.on("data", (data) => {
      out += data;
    });
    const timer = setTimeout(() => child.kill("SIGKILL"), 120_000);
    child.on("close", (code) => {
      clearTimeout(timer);
      resolve({ code, out });
    });
    // A script that refuses its arguments can end before it reads the input.
    child.stdin.on("error", (error) => {
      if (error.code !== "EPIPE") throw error;
    });
    child.stdin.end(input);
  });
}

function runSh(shell, cwd, args, options = {}) {
  return exec(shell.command, [...shell.args, shScript, ...args], {
    cwd,
    ...options,
    env: { ...shell.env, ...options.env },
  });
}

function runPs(exe, cwd, args, stub, { flags = "", ...options } = {}) {
  const quoted = args.map((arg) => `'${arg.replaceAll("'", "''")}'`).join(" ");
  // A real console passes typed text as Unicode. Piped input needs UTF-8 set for the same.
  const utf8 = "try { [Console]::InputEncoding = New-Object Text.UTF8Encoding($false) } catch { }";
  const command = `${utf8}; & ([scriptblock]::Create((irm '${stub.base}/code/submit.ps1'))) ${quoted} ${flags}; Write-Host "after: $LASTEXITCODE"; exit $LASTEXITCODE`;
  return exec(exe, ["-NoProfile", "-Command", command], { cwd, ...options });
}

let counter = 0;
function project(files) {
  counter += 1;
  const dir = path.join(work, `p${counter}`);
  mkdirSync(dir, { recursive: true });
  for (const [name, content] of Object.entries(files)) {
    const file = path.join(dir, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, content);
  }
  return realpathSync(dir);
}

function git(cwd, ...args) {
  const result = spawnSync("git", args, { cwd, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
}

function gitProject() {
  const dir = project({
    "src/Main.java": tricky,
    "src/notes.md": "# Notes\n",
    "src/with space \u00e9.py": "print('ok')\n",
    Makefile: "all:\n\techo ok\n",
    "empty.txt": "",
    ".env": "API_KEY=1\n",
    "config/secrets.yaml": "key: 1\n",
    "keys/server.txt": "-----BEGIN RSA PRIVATE KEY-----\nabc\n",
    "ignored.txt": "ignored\n",
    ".gitignore": "ignored.txt\n",
    "node_modules/pkg/index.js": "module.exports = 1;\n",
    "package-lock.json": "{}\n",
    "app.min.js": "var a=1;\n",
    "logo.png": Buffer.from([0x89, 0x50, 0x4e, 0x47, 0, 1, 2]),
    "data.txt": Buffer.from("a\u0000b"),
    "latin1.txt": Buffer.from([0x63, 0x61, 0x66, 0xe9, 0x0a]),
    "big.txt": "x".repeat(120 * 1024),
  });
  if (!windows) symlinkSync("src/notes.md", path.join(dir, "link.txt"));
  git(dir, "init", "-q");
  git(dir, "add", "src/Main.java");
  return dir;
}

const gitExpected = [
  "Makefile",
  "empty.txt",
  "src/Main.java",
  "src/notes.md",
  "src/with space \u00e9.py",
];

function plainProject() {
  return project({
    "README.md": "# Read me\n",
    "src/deep/nested/A.kt": "class A\n",
    "build/x.js": "1\n",
    "target/y.rs": "fn main() {}\n",
    ".venv/z.py": "1\n",
    "node_modules/a.js": "1\n",
    "Bin/tool.cs": "class T {}\n",
    "id_rsa.txt": "nope\n",
  });
}

function checkSent(stub, expected) {
  assert.equal(stub.requests.length, 1, "one request");
  const [request] = stub.requests;
  assert.equal(request.method, "POST");
  assert.equal(request.url, `/v1/code/sessions/${session}/bundle`);
  assert.equal(request.headers.authorization, `Bearer ${token}`);
  assert.match(request.headers["content-type"], /^application\/json/);
  const body = JSON.parse(request.body);
  assert.equal(body.consent, true);
  assert.deepEqual(body.files.map((file) => file.path).sort(), [...expected].sort());
  return body;
}

// Cases that both scripts share. send(dir, args, options) runs one script; base() is the stub URL.
function sharedTests(send, reset, base, requests) {
  test("2xx with status failed: review is not available", async () => {
    reset(200, { status: "failed" });
    const { code, out } = await send(plainProject(), [session, token, base()], { input: "y\n" });
    assert.equal(code, 1, out);
    assert.match(out, /Review is not available now\. Go back to the browser\./);
    assert.doesNotMatch(out, /Sent /);
  });

  test("429: no reviews left today", async () => {
    reset(429, { title: "Too Many Requests", detail: "Daily limit" });
    const { code, out } = await send(plainProject(), [session, token, base()], { input: "y\n" });
    assert.equal(code, 1, out);
    assert.match(out, /No reviews left today\. Try again tomorrow\./);
  });

  test("long notes: cut to 2000 characters", async () => {
    reset();
    const { code, out } = await send(plainProject(), [session, token, base()], {
      input: `y\n${longNotes}\n`,
    });
    assert.equal(code, 0, out);
    assert.match(out, /The notes were cut to 2000 characters\./);
    const notes = JSON.parse(requests()[0].body).notes;
    assert.equal([...notes].length, 2000);
    assert.equal(notes, [...longNotes].slice(0, 2000).join(""));
  });

  test("session ID and token: strict format", async () => {
    reset();
    const dir = plainProject();
    const cases = [
      [["1234", token], /session ID is not valid/],
      [[session.replaceAll("-", ""), token], /session ID is not valid/],
      [[session, token.slice(1)], /upload token is not valid/],
      [[session, `${token.slice(1)}.`], /upload token is not valid/],
    ];
    for (const [args, pattern] of cases) {
      const { code, out } = await send(dir, [...args, base()], { input: "y\n" });
      assert.equal(code, 1, out);
      assert.match(out, pattern);
    }
    assert.equal(requests().length, 0);
  });
}

before(async () => {
  if (!has("git")) throw new Error("git is required for these tests");
});
after(() => rmSync(work, { recursive: true, force: true }));

for (const shell of shells) {
  describe(`submit.sh under ${shell.name}`, () => {
    let stub;
    before(async () => {
      stub = await startStub();
    });
    after(async () => stub.close());
    const reset = (status = 200, body = { status: "received" }) => {
      stub.requests.length = 0;
      stub.reply = { status, body };
    };

    test("git folder: filters files and escapes content", async () => {
      reset();
      const dir = gitProject();
      const { code, out } = await runSh(shell, dir, [session, token, `${stub.base}/`], {
        input: 'y\nUses a "queue" \\ ok \u00e9\n',
      });
      assert.equal(code, 0, out);
      const body = checkSent(stub, gitExpected);
      const file = (name) => body.files.find((entry) => entry.path === name).content;
      assert.equal(file("src/Main.java"), tricky);
      assert.equal(file("empty.txt"), "");
      assert.equal(file("Makefile"), "all:\n\techo ok\n");
      assert.equal(body.notes, 'Uses a "queue" \\ ok \u00e9');
      assert.match(out, /Skipped, may hold a secret: \.env/);
      assert.match(out, /Skipped, may hold a secret: config\/secrets\.yaml/);
      assert.match(out, /Skipped, may hold a secret: keys\/server\.txt/);
      assert.match(out, /Skipped, larger than 100 KB: big\.txt/);
      assert.match(out, /Total: 5 files/);
      assert.match(out, /Status: received\./);
      assert.match(out, /Go back to the browser tab\./);
    });

    test("plain folder: walks and skips build folders", async () => {
      reset();
      const dir = plainProject();
      const { code, out } = await runSh(shell, dir, [session, token, stub.base], {
        input: "yes\n\n",
      });
      assert.equal(code, 0, out);
      const body = checkSent(stub, ["README.md", "src/deep/nested/A.kt"]);
      assert.equal("notes" in body, false);
      assert.match(out, /Skipped, may hold a secret: id_rsa\.txt/);
    });

    test("no answer or no: nothing is sent", async () => {
      reset();
      const dir = plainProject();
      for (const input of ["n\n", ""]) {
        const { code, out } = await runSh(shell, dir, [session, token, stub.base], { input });
        assert.equal(code, 1, out);
        assert.match(out, /Nothing was sent\./);
        // A program with no terminal learns what to do next. A person who said no does not.
        assert.equal(/run the command again with --yes/.test(out), input === "");
      }
      assert.equal(stub.requests.length, 0);
    });

    test("--yes and --notes: sends with no question", async () => {
      reset();
      const dir = plainProject();
      const send = (...args) => runSh(shell, dir, [session, token, stub.base, ...args]);
      const first = await send("--yes");
      assert.equal(first.code, 0, first.out);
      assert.match(first.out, /Files to send:/);
      assert.doesNotMatch(first.out, /\[y\/N\]/);
      assert.equal("notes" in checkSent(stub, ["README.md", "src/deep/nested/A.kt"]), false);
      reset();
      const second = await send("--notes", 'Two words, "quoted"', "--yes");
      assert.equal(second.code, 0, second.out);
      const body = checkSent(stub, ["README.md", "src/deep/nested/A.kt"]);
      assert.equal(body.notes, 'Two words, "quoted"');
      reset();
      const wrong = await send("--force");
      assert.equal(wrong.code, 1);
      assert.match(wrong.out, /Unknown option: --force\. Use --yes or --notes TEXT\./);
      assert.equal(stub.requests.length, 0);
    });

    test("over 200 KB: lists the largest files and stops", async () => {
      reset();
      const dir = project({
        "a.txt": "a".repeat(90 * 1024),
        "b.txt": "b".repeat(80 * 1024),
        "c.txt": "c".repeat(70 * 1024),
      });
      const { code, out } = await runSh(shell, dir, [session, token, stub.base], { input: "y\n" });
      assert.equal(code, 1, out);
      assert.match(out, /Largest files:\n\s+90\.0 KB {2}a\.txt\n\s+80\.0 KB {2}b\.txt/);
      assert.match(out, /Error: The files are 240\.0 KB\. The limit is 200 KB\./);
      assert.equal(stub.requests.length, 0);
    });

    test("body over 300 KB after escaping: stops", async () => {
      reset();
      const dir = project({ "a.txt": '"'.repeat(95 * 1024), "b.txt": "\\".repeat(95 * 1024) });
      const { code, out } = await runSh(shell, dir, [session, token, stub.base], { input: "y\n" });
      assert.equal(code, 1, out);
      assert.match(out, /too large after encoding/);
      assert.equal(stub.requests.length, 0);
    });

    test("server error: prints the reason", async () => {
      reset(401, { error: "The upload token has expired." });
      const dir = plainProject();
      const { code, out } = await runSh(shell, dir, [session, token, stub.base], { input: "y\n" });
      assert.equal(code, 1, out);
      assert.match(out, /Error: The upload token has expired\. \(HTTP 401\)/);
    });

    test("bad input: usage, bad ids, home folder, no server", async () => {
      reset();
      const dir = plainProject();
      const cases = [
        [[], /Usage: sh submit\.sh/],
        [["../x", token], /session ID is not valid/],
        [[session, "a b"], /upload token is not valid/],
        [[session, token, "ftp://x"], /must start with http/],
        [[session, token, "http://127.0.0.1:1"], /Cannot connect to http:\/\/127\.0\.0\.1:1\./],
      ];
      for (const [args, pattern] of cases) {
        const { code, out } = await runSh(shell, dir, args, { input: "y\n" });
        assert.equal(code, 1, out);
        assert.match(out, pattern);
      }
      const home = await runSh(shell, dir, [session, token, stub.base], { env: { HOME: dir } });
      assert.equal(home.code, 1, home.out);
      assert.match(home.out, /Run this command in your project folder\./);
      assert.equal(stub.requests.length, 0);
    });

    sharedTests(
      (dir, args, options) => runSh(shell, dir, args, options),
      reset,
      () => stub.base,
      () => stub.requests,
    );
  });
}

// The real command: curl | sh, with the answers typed on a terminal (/dev/tty). A Python
// helper runs the line in a new pseudo terminal and types each answer after its prompt.
const ptyHelper = `
import os, pty, sys
line, answers = sys.argv[1], sys.argv[2:]
prompts = [b"[y/N] ", b"(optional): "]
pid, fd = pty.fork()
if pid == 0:
    os.execvp("sh", ["sh", "-c", line])
out, step, seen = b"", 0, 0
while True:
    try:
        data = os.read(fd, 4096)
    except OSError:
        break
    if not data:
        break
    out += data
    if step < len(answers) and prompts[step] in out[seen:]:
        os.write(fd, answers[step].encode() + b"\\n")
        step, seen = step + 1, len(out)
status = os.waitpid(pid, 0)[1]
sys.stdout.write(out.decode("utf-8", "replace"))
sys.exit(os.waitstatus_to_exitcode(status))
`;
if (!windows && has("python3") && has("curl")) {
  describe("curl | sh with a terminal", () => {
    test("reads the answers from /dev/tty", async () => {
      const stub = await startStub();
      try {
        const dir = plainProject();
        const line = `curl -fsSL ${stub.base}/code/submit.sh | sh -s -- ${session} ${token} ${stub.base}`;
        const args = ["-c", ptyHelper, line, "y", "tty note"];
        const { code, out } = await exec("python3", args, { cwd: dir });
        assert.equal(code, 0, out);
        const body = checkSent(stub, ["README.md", "src/deep/nested/A.kt"]);
        assert.equal(body.notes, "tty note");
      } finally {
        await stub.close();
      }
    });
  });
}

for (const exe of powershells) {
  describe(`submit.ps1 under ${exe}`, () => {
    let stub;
    before(async () => {
      stub = await startStub();
    });
    after(async () => stub.close());
    const reset = (status = 200, body = { status: "received" }) => {
      stub.requests.length = 0;
      stub.reply = { status, body };
    };

    test("git folder: filters files and escapes content", async () => {
      reset();
      const dir = gitProject();
      const { code, out } = await runPs(exe, dir, [session, token, `${stub.base}/`], stub, {
        input: 'y\nUses a "queue" \\ ok\n',
      });
      assert.equal(code, 0, out);
      const body = checkSent(stub, gitExpected);
      const file = (name) => body.files.find((entry) => entry.path === name).content;
      assert.equal(file("src/Main.java"), tricky);
      assert.equal(file("empty.txt"), "");
      assert.equal(body.notes, 'Uses a "queue" \\ ok');
      assert.match(out, /Skipped, may hold a secret: \.env/);
      assert.match(out, /Skipped, may hold a secret: keys\/server\.txt/);
      assert.match(out, /Skipped, larger than 100 KB: big\.txt/);
      assert.match(out, /Go back to the browser tab\./);
    });

    test("plain folder: walks and skips build folders", async () => {
      reset();
      const dir = plainProject();
      const { code, out } = await runPs(exe, dir, [session, token, stub.base], stub, {
        input: "y\n\n",
      });
      assert.equal(code, 0, out);
      const body = checkSent(stub, ["README.md", "src/deep/nested/A.kt"]);
      assert.equal("notes" in body, false);
    });

    test("-Yes and -Notes: sends with no question", async () => {
      reset();
      const dir = plainProject();
      const { code, out } = await runPs(exe, dir, [session, token, stub.base], stub, {
        flags: "-Notes 'Two words' -Yes",
      });
      assert.equal(code, 0, out);
      assert.doesNotMatch(out, /\[y\/N\]/);
      assert.equal(checkSent(stub, ["README.md", "src/deep/nested/A.kt"]).notes, "Two words");
      reset();
      const none = await runPs(exe, dir, [session, token, stub.base], stub);
      assert.equal(none.code, 1, none.out);
      assert.match(none.out, /run the command again with -Yes/);
      assert.equal(stub.requests.length, 0);
    });

    test("no: nothing is sent", async () => {
      reset();
      const dir = plainProject();
      const { code, out } = await runPs(exe, dir, [session, token, stub.base], stub, {
        input: "n\n",
      });
      assert.equal(code, 1, out);
      assert.match(out, /Nothing was sent\./);
      // The script block must not close the caller's window: the next statement still runs.
      assert.match(out, /after: 1/);
      assert.equal(stub.requests.length, 0);
    });

    test("over 200 KB: lists the largest files and stops", async () => {
      reset();
      const dir = project({
        "a.txt": "a".repeat(90 * 1024),
        "b.txt": "b".repeat(80 * 1024),
        "c.txt": "c".repeat(70 * 1024),
      });
      const { code, out } = await runPs(exe, dir, [session, token, stub.base], stub, {
        input: "y\n",
      });
      assert.equal(code, 1, out);
      assert.match(out, /Largest files:\r?\n\s+90\.0 KB {2}a\.txt/);
      assert.match(out, /Error: The files are 240\.0 KB\. The limit is 200 KB\./);
      assert.equal(stub.requests.length, 0);
    });

    test("server error and bad input", async () => {
      reset(401, { error: "The upload token has expired." });
      const dir = plainProject();
      const failed = await runPs(exe, dir, [session, token, stub.base], stub, { input: "y\n" });
      assert.equal(failed.code, 1, failed.out);
      assert.match(failed.out, /Error: The upload token has expired\. \(HTTP 401\)/);
      const bad = await runPs(exe, dir, ["../x", token, stub.base], stub);
      assert.equal(bad.code, 1, bad.out);
      assert.match(bad.out, /session ID is not valid/);
    });

    sharedTests(
      (dir, args, options) => runPs(exe, dir, args, stub, options),
      reset,
      () => stub.base,
      () => stub.requests,
    );
  });
}
