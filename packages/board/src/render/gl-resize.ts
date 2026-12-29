import { RendererUnavailableError } from "./renderer-capacity";

/** Keep the last image while queued GPU work finishes. Never block the input thread. */
export class DrawingBuffer {
  private width = 300;
  private height = 150;
  private fence: WebGLSync | null = null;
  private drawn = false;
  constructor(
    private readonly canvas: HTMLCanvasElement | OffscreenCanvas,
    private readonly gl: WebGL2RenderingContext,
  ) {}
  get pending() {
    return this.width !== this.canvas.width || this.height !== this.canvas.height;
  }
  resize(width: number, height: number, dpr: number) {
    this.width = Math.max(1, Math.round(width * dpr));
    this.height = Math.max(1, Math.round(height * dpr));
    if ("style" in this.canvas) {
      this.canvas.style.width = `${width}px`;
      this.canvas.style.height = `${height}px`;
    }
    if (!this.pending) this.clearFence();
  }
  private clearFence() {
    if (this.fence) this.gl.deleteSync(this.fence);
    this.fence = null;
  }
  ready() {
    if (!this.pending) return true;
    const gl = this.gl;
    if (this.drawn) {
      if (!this.fence) {
        this.fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
        if (!this.fence) throw new RendererUnavailableError("The GPU resize fence is unavailable.");
        gl.flush();
        return false;
      }
      const status = gl.clientWaitSync(this.fence, 0, 0);
      if (status === gl.TIMEOUT_EXPIRED) return false;
      this.clearFence();
      if (status === gl.WAIT_FAILED)
        throw new RendererUnavailableError("The GPU resize fence failed.");
    }
    if (this.canvas.width !== this.width) this.canvas.width = this.width;
    if (this.canvas.height !== this.height) this.canvas.height = this.height;
    gl.viewport(0, 0, this.width, this.height);
    return true;
  }
  didDraw() {
    this.drawn = true;
  }
  destroy() {
    this.clearFence();
  }
}
