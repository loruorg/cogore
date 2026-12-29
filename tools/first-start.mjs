import { spawn } from "node:child_process";

/**
 * Starts a new executable once and waits for its exit. On macOS the first start of a new
 * file waits for a system scan, which takes minutes for the debug API. Server start
 * timeouts must not include that wait. The argument is not a command, so the program
 * stops at once.
 */
export function firstStart(binary) {
  return new Promise((resolve, reject) => {
    const child = spawn(binary, ["first-start"], { stdio: "ignore", env: {} });
    child.once("error", reject);
    child.once("exit", () => resolve());
  });
}
