import { boardColor } from "./color";
import { glProgram } from "./gl-program";
import { DOT_STEP, dotStrength } from "./tones";

const vertex = `#version 300 es
void main() {
  vec2 corner=vec2(gl_VertexID==1 ? 3. : -1., gl_VertexID==2 ? 3. : -1.);
  gl_Position=vec4(corner,0.,1.);
}`;
const fragment = `#version 300 es
precision highp float;
uniform vec3 camera;
uniform vec2 buffer;
uniform float ratio;
uniform vec4 dot;
out vec4 color;
void main() {
  // Screen position in CSS px, from the top left like the board camera.
  vec2 screen=vec2(gl_FragCoord.x,buffer.y-gl_FragCoord.y)/ratio;
  vec2 world=(screen-camera.xy)/camera.z;
  vec2 offset=(fract(world/${DOT_STEP}.+.5)-.5)*${DOT_STEP}.*camera.z;
  float alpha=(1.-smoothstep(.45,1.25,length(offset)))*dot.a;
  color=vec4(dot.rgb*alpha,alpha);
}`;

/** One full-screen pass of faint ground dots. The camera is a uniform; nothing is retained. */
export async function groundDots(gl: WebGL2RenderingContext) {
  const program = await glProgram(gl, vertex, fragment);
  const vao = gl.createVertexArray();
  const camera = gl.getUniformLocation(program, "camera"),
    buffer = gl.getUniformLocation(program, "buffer"),
    ratio = gl.getUniformLocation(program, "ratio"),
    dot = gl.getUniformLocation(program, "dot");
  let css = "",
    rgba: readonly number[] = [0, 0, 0, 0];
  return {
    draw(view: { x: number; y: number; zoom: number }, color: string, dpr: number) {
      const strength = dotStrength(view.zoom);
      if (strength <= 0 || !color) return;
      if (css !== color) {
        css = color;
        rgba = boardColor(color);
      }
      gl.useProgram(program);
      gl.bindVertexArray(vao);
      gl.uniform3f(camera, view.x, view.y, view.zoom);
      gl.uniform2f(buffer, gl.drawingBufferWidth, gl.drawingBufferHeight);
      gl.uniform1f(ratio, dpr);
      gl.uniform4f(dot, rgba[0] ?? 0, rgba[1] ?? 0, rgba[2] ?? 0, (rgba[3] ?? 1) * strength);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindVertexArray(null);
    },
    destroy() {
      gl.deleteProgram(program);
      gl.deleteVertexArray(vao);
    },
  };
}
