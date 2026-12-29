import { test } from "@playwright/test";

/*
 * The board draws with WebGL only in its renderer worker; without it the board uses Canvas.
 * Headless Firefox on a Linux host with no GPU (CI and the test hosts) has no WebGL, and
 * WebKit has no WebGL in workers. So the WebGL renderer cases run on the Chromium projects,
 * the shader proofs that use WebGL2 in the page also run on WebKit, and the Canvas fallback
 * cases run on every project.
 */
export const webglRendererReason =
  "WebGL renderer case: headless Firefox on Linux has no WebGL and WebKit has no WebGL in workers.";
export const webglPageReason = "WebGL2 shader proof: headless Firefox on Linux has no WebGL.";

/** Skip a WebGL renderer case outside Chromium. Call it first in the test body. */
export function webglRendererOnly(browserName: string) {
  test.skip(browserName !== "chromium", webglRendererReason);
}

/** Skip every case of a file that has only WebGL renderer cases. Call it at the file top. */
export function webglRendererFile() {
  test.skip(({ browserName }) => browserName !== "chromium", webglRendererReason);
}

/** Skip a shader proof that needs WebGL2 in the page where the browser has none. */
export function webglPageOnly(browserName: string) {
  test.skip(browserName === "firefox", webglPageReason);
}
