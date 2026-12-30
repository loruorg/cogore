import { glProgram } from "./gl-program";

/** Side of the test picture in pixels, and the work for each pixel. */
const SIDE = 1024;
const STEPS = 64;
/** A graphics chip draws the test picture in 4 to 9 ms. A laptop processor needs 29 ms or more. */
export const FAST_MS = 14;
const DRAWS = 3;
/** Stop waiting for a test picture. Such a renderer is slow in any case. */
const GIVE_UP_MS = 1000;

const vertex = `#version 300 es
void main() {
  gl_Position = vec4(vec2((gl_VertexID << 1) & 2, gl_VertexID & 2) * 2.0 - 1.0, 0.0, 1.0);
}`;
const fragment = `#version 300 es
precision highp float;
uniform float seed;
out vec4 color;
void main() {
  float value = seed;
  for (int step = 0; step < ${STEPS}; step++)
    value = sin(value + gl_FragCoord.x * 0.01 * float(step));
  color = vec4(value, 0.0, 0.0, 1.0);
}`;

/** Milliseconds until the queued draws are complete. Never blocks the thread. */
async function finished(gl: WebGL2RenderingContext): Promise<number> {
  const begin = performance.now();
  const fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
  if (!fence) return Infinity;
  gl.flush();
  try {
    for (;;) {
      const status = gl.clientWaitSync(fence, 0, 0);
      const elapsed = performance.now() - begin;
      if (status === gl.WAIT_FAILED || gl.isContextLost() || elapsed > GIVE_UP_MS) return Infinity;
      if (status !== gl.TIMEOUT_EXPIRED) return elapsed;
      await new Promise<void>((resolve) => setTimeout(resolve, 0));
    }
  } finally {
    gl.deleteSync(fence);
  }
}

/**
 * True when WebGL draws on graphics hardware. Some browsers draw it on the processor, in the
 * same process that draws the whole window, and still report a graphics chip. A large live
 * picture then freezes the browser. So this measures: a short draw off screen, timed.
 */
export async function fastGraphics(gl: WebGL2RenderingContext): Promise<boolean> {
  let program: WebGLProgram;
  try {
    program = await glProgram(gl, vertex, fragment);
  } catch {
    return false;
  }
  const vao = gl.createVertexArray(),
    texture = gl.createTexture(),
    framebuffer = gl.createFramebuffer();
  try {
    if (!vao || !texture || !framebuffer) return false;
    gl.bindVertexArray(vao);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, SIDE, SIDE);
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    gl.viewport(0, 0, SIDE, SIDE);
    gl.useProgram(program);
    const seed = gl.getUniformLocation(program, "seed");
    // The first draw also pays for the setup of the program. Any fast draw is proof enough: a
    // busy page can only make a draw look slower.
    for (let draw = 0; draw <= DRAWS; draw++) {
      gl.uniform1f(seed, draw);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      if ((await finished(gl)) <= FAST_MS) return true;
    }
    return false;
  } finally {
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
    gl.bindTexture(gl.TEXTURE_2D, null);
    gl.bindVertexArray(null);
    gl.useProgram(null);
    gl.deleteFramebuffer(framebuffer);
    gl.deleteTexture(texture);
    gl.deleteVertexArray(vao);
    gl.deleteProgram(program);
  }
}
