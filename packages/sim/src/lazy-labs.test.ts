import { expect, it, vi } from "vitest";
import { createLabCalls, createLabLoader, type LabModule } from "./lazy-labs";

function module(version = "1.0.0"): LabModule {
  return {
    default: vi.fn(async () => ({})),
    sim_version: () => version,
    lab_json: () => "{}",
    run_json: () => "{}",
  };
}

it("loads no lab until called, then shares one load and initialization", async () => {
  const engine = module();
  const load = vi.fn(async () => engine);
  const get = createLabLoader(load, () => "1.0.0");
  expect(load).not.toHaveBeenCalled();
  const [a, b] = await Promise.all([get(), get()]);
  expect(a).toBe(b);
  expect(load).toHaveBeenCalledTimes(1);
  expect(engine.default).toHaveBeenCalledTimes(1);
});

it("rejects a different module version and permits a later load after failure", async () => {
  const load = vi.fn().mockResolvedValueOnce(module("2.0.0")).mockResolvedValueOnce(module());
  const get = createLabLoader(load, () => "1.0.0");
  await expect(get()).rejects.toThrow("version");
  await expect(get()).resolves.toBeDefined();
  expect(load).toHaveBeenCalledTimes(2);
});

it("uses the exact native lab input and loaded price table for a full report", async () => {
  const engine = module();
  engine.run_json = vi.fn(() => '{"report":{"pass":true},"hash":[17]}');
  const load = vi.fn(async () => engine);
  const calls = createLabCalls(load, () => "1.0.0");
  const options = '{"seed":"18446744073709551615","hintTier":2,"par":{"parts":7}}';
  const input =
    '{"level":{"lab":{"kind":"tx","invariants":[{"kind":"sum_at_least","rows":["a"],"minimum":1}]}},"board":{"parts":[]},"seed":"18446744073709551615","options":{"hintTier":2},"par":{"parts":7}}';
  const prices = '{"version":"historical","items":{"host":{"monthly":17}}}';
  const host = { run: vi.fn(), input_json: vi.fn(() => input) };
  expect(load).not.toHaveBeenCalled();
  expect(await calls.run(host, options, prices)).toBe('{"report":{"pass":true},"hash":[17]}');
  expect(host.input_json).toHaveBeenCalledWith(options);
  expect(engine.run_json).toHaveBeenCalledWith(input, prices);
  expect(host.run).not.toHaveBeenCalled();
});

it("shares one load between raw replay and full report calls", async () => {
  const engine = module();
  engine.lab_json = vi.fn(() => '{"pass":true}');
  engine.run_json = vi.fn(() => '{"report":{"pass":true}}');
  const load = vi.fn(async () => engine);
  const calls = createLabCalls(load, () => "1.0.0");
  await Promise.all([
    calls.lab('{"spec":{"kind":"tx"},"seed":"9"}'),
    calls.run({ run: vi.fn(), input_json: () => "native-input" }, "options", "prices"),
  ]);
  expect(load).toHaveBeenCalledTimes(1);
  expect(engine.default).toHaveBeenCalledTimes(1);
});

it("uses the held combined API only when that capability exists", async () => {
  const combined = vi.fn((input: string) => input);
  const host = { run: vi.fn(() => "combined-report") };
  const held = createLabCalls(undefined, () => "1.0.0", combined);
  expect(await held.lab("full-input")).toBe("full-input");
  expect(await held.run(host, "options", "prices")).toBe("combined-report");
  expect(host.run).toHaveBeenCalledWith("options");
  const missing = createLabCalls(undefined, () => "1.0.0");
  await expect(missing.lab("full-input")).rejects.toThrow("not available");
  await expect(missing.run(host, "options", "prices")).rejects.toThrow("not available");
  expect(host.run).toHaveBeenCalledTimes(1);
});

it("rejects split report calls when core cannot supply the native input", async () => {
  const load = vi.fn(async () => module());
  const calls = createLabCalls(load, () => "1.0.0");
  await expect(calls.run({ run: vi.fn() }, "options", "prices")).rejects.toThrow(
    "native lab input",
  );
  expect(load).not.toHaveBeenCalled();
});

it("rejects a current core without legacy methods before loading an old lab", async () => {
  const load = vi.fn(async () => module());
  const current = { run_summary: vi.fn(() => "current-report") };
  const split = createLabCalls(load, () => "1.0.0");
  await expect(split.run(current, "options", "prices")).rejects.toThrow("native lab input");
  const combined = createLabCalls(undefined, () => "1.0.0", vi.fn());
  await expect(combined.run(current, "options", "prices")).rejects.toThrow("not available");
  expect(load).not.toHaveBeenCalled();
  expect(current.run_summary).not.toHaveBeenCalled();
});

it("constructs one typed lazy session without asking core to parse lab data", async () => {
  const host = { set_board: vi.fn(), input_json: vi.fn(), run: vi.fn(), free: vi.fn() };
  const construct = vi.fn(function (this: unknown) {
    void this;
    return host;
  });
  const engine = { ...module(), WasmLabSession: construct } as unknown as LabModule;
  const load = vi.fn(async () => engine);
  const calls = createLabCalls(load, () => "1.0.0");
  const [session] = await Promise.all([
    calls.session("exact level", "exact prices", "catalog"),
    calls.lab("raw replay"),
  ]);
  expect(session).toBe(host);
  expect(construct).toHaveBeenCalledWith("exact level", "exact prices", "catalog");
  expect(load).toHaveBeenCalledTimes(1);
  expect(engine.default).toHaveBeenCalledTimes(1);
});

it("uses only the V2 static entry for a V2 catalog", async () => {
  const host = { set_board: vi.fn(), input_json: vi.fn(), run: vi.fn(), free: vi.fn() };
  const construct = Object.assign(vi.fn(), { work_queue_v2: vi.fn(() => host) });
  const engine = { ...module(), WasmLabSession: construct } as unknown as LabModule;
  const calls = createLabCalls(
    async () => engine,
    () => "1.0.0",
  );
  expect(await calls.session("v2-level", "matching-prices", "version", "six-roles")).toBe(host);
  expect(construct.work_queue_v2).toHaveBeenCalledWith("v2-level", "matching-prices", "six-roles");
  expect(construct).not.toHaveBeenCalled();
});

it("rejects a V2 catalog if split module or static entry is missing", async () => {
  const construct = vi.fn();
  const combined = vi.fn();
  const absent = createLabCalls(undefined, () => "1.0.0", combined);
  await expect(absent.session("v2", "prices", "version", "catalog")).rejects.toThrow(
    "not available",
  );
  for (const engine of [
    module(),
    { ...module(), WasmLabSession: construct } as unknown as LabModule,
  ]) {
    const calls = createLabCalls(
      async () => engine,
      () => "1.0.0",
    );
    await expect(calls.session("v2", "prices", "version", "catalog")).rejects.toThrow(
      "V2 queue catalog",
    );
  }
  expect(construct).not.toHaveBeenCalled();
  expect(combined).not.toHaveBeenCalled();
});
