import { createApiClient } from "@cogore/api-client";
import * as v from "valibot";
import { describe, expect, it, vi } from "vitest";
import { createSession, deleteSession, isClosed, readSession, uploadCommands } from "./api";
import { phaseOf, resumePhase, stepOf } from "./flow";
import { markedRead, type SavedSession, savedSession, saveSession, setRead } from "./local";
import { markdownHtml } from "./markdown";
import { problemDescription, problemsFor } from "./problem";
import { readProblems } from "./problems";
import { CreatedSchema, type Session } from "./session";

vi.mock("../../state/local", () => ({
  guest: async () => ({ id: "4b1f4a8e-8d7f-4c39-9a52-0c3f1d2e5a61", createdAt: "" }),
}));

function memory() {
  const items = new Map<string, string>();
  return {
    getItem: (key: string) => items.get(key) ?? null,
    setItem: (key: string, value: string) => void items.set(key, value),
    removeItem: (key: string) => void items.delete(key),
    items,
  };
}

const saved: SavedSession = {
  sessionId: "c8f1e6a2-1b2c-4d3e-8f90-123456789abc",
  uploadToken: "Zm9v".repeat(10) + "abc",
  expiresAt: "2026-10-30T12:00:00Z",
  level: "senior",
  language: "python",
};

const feedback = {
  verdict: "at" as const,
  summary: "Clear owner for each rule.",
  rubric: [{ id: "correctness", score: 3, note: "Good tests." }],
  strengths: ["One lock."],
  improvements: ["Name the states."],
  debrief: [{ id: "q1", note: "Clear." }],
};

describe("code problems", () => {
  const problems = readProblems();
  it("loads every problem file, easy first", () => {
    expect(problems.length).toBeGreaterThan(0);
    const order = ["easy", "medium", "hard"];
    const ranks = problems.map((problem) => order.indexOf(problem.difficulty));
    expect(ranks).toEqual([...ranks].sort((a, b) => a - b));
  });
  it("gives each problem page a description of 120 to 155 characters", () => {
    for (const problem of problems) {
      const text = problemDescription(problem.brief, [
        "An object-oriented design problem with a full write-up and AI feedback. Free.",
        "Object-oriented design practice.",
      ]);
      expect([...text].length, problem.id).toBeGreaterThanOrEqual(120);
      expect([...text].length, problem.id).toBeLessThanOrEqual(155);
    }
  });
  it("finds the problems that name a level or a concept", () => {
    const [first] = problems;
    if (!first) return;
    expect(problemsFor(problems, "relatedLevels", first.relatedLevels[0] ?? "")).toContain(first);
    expect(problemsFor(problems, "concepts", "no-such-concept")).toEqual([]);
  });
});

describe("write-up markdown", () => {
  it("renders headings, lists, code and inline marks", () => {
    const html = markdownHtml(
      "Start with `FitTable`.\n\n### Choose a bay\n\n- one\n- **two**\n\n1. first\n2. second\n\n```\na < b\n```",
    );
    expect(html).toBe(
      [
        "<p>Start with <code>FitTable</code>.</p>",
        "<h4>Choose a bay</h4>",
        "<ul><li>one</li><li><strong>two</strong></li></ul>",
        "<ol><li>first</li><li>second</li></ol>",
        "<pre><code>a &lt; b</code></pre>",
      ].join("\n"),
    );
  });
  it("escapes raw HTML and keeps only safe links", () => {
    expect(markdownHtml("<script>x</script> [a](/learn/cache) [b](javascript:x)")).toBe(
      '<p>&lt;script&gt;x&lt;/script&gt; <a href="/learn/cache">a</a> b</p>',
    );
    expect(markdownHtml("snake_case_name and 2 * 3 * 4")).toBe(
      "<p>snake_case_name and 2 * 3 * 4</p>",
    );
  });
});

describe("local practice state", () => {
  it("keeps the problems marked read", () => {
    const store = memory();
    expect(markedRead(store).size).toBe(0);
    setRead("elevator", true, store);
    setRead("parking-lot", true, store);
    expect([...markedRead(store)]).toEqual(["elevator", "parking-lot"]);
    setRead("elevator", false, store);
    setRead("parking-lot", false, store);
    expect(store.items.size).toBe(0);
    store.setItem("cogore:code-read", "{bad");
    expect(markedRead(store).size).toBe(0);
  });
  it("resumes an open session until it expires, and a finished one after", () => {
    const store = memory();
    const before = Date.parse("2026-10-30T11:00:00Z");
    const after = Date.parse("2026-10-30T13:00:00Z");
    saveSession("elevator", saved, store);
    expect(savedSession("elevator", before, store)).toEqual(saved);
    expect(savedSession("elevator", after, store)).toBeNull();
    expect(store.items.size).toBe(0);
    saveSession("elevator", { ...saved, feedback, questions: [] }, store);
    expect(savedSession("elevator", after, store)?.feedback?.verdict).toBe("at");
    saveSession("elevator", { ...saved, uploadToken: "a'b" }, store);
    expect(savedSession("elevator", before, store)).toBeNull();
  });
});

describe("practice flow", () => {
  const state = (status: Session["status"], extra: Partial<Session> = {}): Session => ({
    status,
    problemId: "elevator",
    level: "senior",
    language: "python",
    ...extra,
  });
  it("maps each server status to a wizard phase and step", () => {
    expect(phaseOf(state("open"), saved)).toEqual({
      kind: "upload",
      session: saved,
      received: false,
    });
    expect(stepOf(phaseOf(state("received"), saved))).toBe("upload");
    const questions = [{ id: "q1", question: "Why one lock?" }];
    expect(phaseOf(state("debrief", { debrief: questions }), saved)).toEqual({
      kind: "questions",
      session: saved,
      questions,
    });
    expect(stepOf(phaseOf(state("grading"), saved))).toBe("questions");
    const done = phaseOf(state("done", { feedback, debrief: questions }), saved);
    expect(done.kind).toBe("feedback");
    expect(stepOf(done)).toBe("feedback");
    expect(done.kind === "feedback" && done.session.feedback).toEqual(feedback);
    expect(phaseOf(state("failed", { error: "budget" }), saved)).toEqual({
      kind: "stopped",
      reason: "closed",
    });
    expect(phaseOf(state("failed", { error: "provider" }), saved)).toEqual({
      kind: "stopped",
      reason: "failed",
    });
    expect(phaseOf(state("expired"), saved)).toEqual({ kind: "stopped", reason: "expired" });
  });
  it("resumes a saved session at its phase", () => {
    expect(resumePhase(saved).kind).toBe("upload");
    expect(resumePhase({ ...saved, feedback, questions: [] }).kind).toBe("feedback");
  });
});

describe("practice API", () => {
  const id = "c8f1e6a2-1b2c-4d3e-8f90-123456789abc";
  const token = "A".repeat(42) + "_";
  const reply = (status: number, body?: unknown) =>
    new Response(body === undefined ? null : JSON.stringify(body), {
      status,
      headers: { "Content-Type": "application/json" },
    });
  const client = (answer: (request: Request) => Response) => {
    const requests: Request[] = [];
    const fetcher = async (input: RequestInfo | URL, init?: RequestInit) => {
      const request = new Request(input, init);
      requests.push(request);
      return answer(request);
    };
    return { requests, client: createApiClient("https://api.test", fetcher as typeof fetch) };
  };
  it("starts a session as a guest and checks the id and token", async () => {
    const { requests, client: api } = client(() =>
      reply(201, { sessionId: id, uploadToken: token, expiresAt: "2026-10-30T12:00:00Z" }),
    );
    const created = await createSession(
      { problemId: "elevator", level: "mid", language: "go" },
      api,
    );
    expect(created.sessionId).toBe(id);
    const [request] = requests;
    expect(request?.url).toBe("https://api.test/v1/code/sessions");
    expect(request?.method).toBe("POST");
    expect(request?.headers.get("X-Cogore-CSRF")).toBe("1");
    expect(request?.headers.get("X-Cogore-Guest")).toBe("4b1f4a8e-8d7f-4c39-9a52-0c3f1d2e5a61");
    expect(await request?.json()).toEqual({ problemId: "elevator", level: "mid", language: "go" });
  });
  it("refuses ids and tokens that are not safe in a shell", async () => {
    const { client: api } = client(() =>
      reply(201, { sessionId: "s;rm -rf", uploadToken: token, expiresAt: "2026-10-30T12:00:00Z" }),
    );
    await expect(
      createSession({ problemId: "elevator", level: "mid", language: "go" }, api),
    ).rejects.toMatchObject({ status: 502 });
    expect(
      v.is(CreatedSchema, { sessionId: id, uploadToken: "a'b", expiresAt: "2026-10-30" }),
    ).toBe(false);
  });
  it("reads a session with the guest id and treats a 503 on create as closed", async () => {
    const reading = client(() =>
      reply(200, { status: "open", problemId: "elevator", level: "mid", language: "go" }),
    );
    expect((await readSession(id, reading.client)).status).toBe("open");
    expect(reading.requests[0]?.headers.get("X-Cogore-Guest")).toBeTruthy();
    const closed = await createSession(
      { problemId: "elevator", level: "mid", language: "go" },
      client(() => reply(503, { detail: "Review is not available now." })).client,
    ).catch((error: unknown) => error);
    expect(isClosed(closed)).toBe(true);
  });
  it("deletes a session, and a session that is gone is fine", async () => {
    const deleting = client(() => new Response(null, { status: 204 }));
    await deleteSession(id, deleting.client);
    expect(deleting.requests[0]?.method).toBe("DELETE");
    await expect(deleteSession(id, client(() => reply(404, {})).client)).resolves.toBeUndefined();
    await expect(deleteSession(id, client(() => reply(500, {})).client)).rejects.toMatchObject({
      status: 500,
    });
  });
  it("builds both upload commands with the API origin as the third argument", () => {
    const commands = uploadCommands(
      "https://staging.cogore.com",
      { sessionId: id, uploadToken: token },
      "https://staging-api.cogore.com",
    );
    const args = `'${id}' '${token}' 'https://staging-api.cogore.com'`;
    expect(commands.unix).toBe(
      `curl -fsSL https://staging.cogore.com/code/submit.sh | sh -s -- ${args}`,
    );
    expect(commands.windows).toBe(
      `& ([scriptblock]::Create((irm https://staging.cogore.com/code/submit.ps1))) ${args}`,
    );
  });
});
