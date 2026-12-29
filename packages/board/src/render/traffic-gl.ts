import type { Camera } from "../model/board";
import { boardColor } from "./color";
import { glProgram } from "./gl-program";
import { PulseVisibility } from "./pulse-visibility";
import type { BoardColors } from "./scene";
import { streamGl } from "./stream-gl";
import { PULSE_CAPACITY, PULSE_FLOATS, TRACE_TEXTURE_WIDTH, type Traffic } from "./traffic";

const vertex = `#version 300 es
precision highp float;
layout(location=0) in vec4 mark;
layout(location=1) in vec4 style;
layout(location=2) in vec4 endFlags;
uniform sampler2D traces;
uniform sampler2D bounds;
uniform sampler2D streamState;
uniform vec2 viewport;
uniform vec3 camera;
uniform float clock;
out vec2 local;
out vec2 screen;
flat out float radius;
flat out float trail;
flat out int kind;
flat out float tone;
flat out float opacity;
vec4 entry(int i) { return texelFetch(traces, ivec2(i % 1024, i / 1024), 0); }
void main() {
  vec2 corner = vec2((gl_VertexID == 1 || gl_VertexID == 2 || gl_VertexID == 4) ? 1. : -1.,
    (gl_VertexID == 2 || gl_VertexID == 4 || gl_VertexID == 5) ? 1. : -1.);
  kind = int(style.x);
  int outcome = int(style.y);
  // A request is a dot with a short soft trail. A write is a ring. A token stream is three dots.
  radius = (kind == 1 ? 2.7 : kind == 4 ? 1.5 : 2.2) * mark.w;
  trail = (kind == 4 ? 0. : 15.) * mark.w;
  vec4 fade = texelFetch(streamState, ivec2(int(mark.x)%1024,int(mark.x)/1024),0);
  // Sparse marks stay over a busy stream. A removed link fades all of its marks.
  opacity = endFlags.z>.5 && fade.w>-.5 ? 1. : 1.-mix(fade.x,fade.y,clamp((clock-fade.z)/120.,0.,1.));
  if (opacity <= 0.) { gl_Position=vec4(2.,2.,0.,1.); return; }
  vec4 header = entry(int(mark.x));
  vec4 box = texelFetch(bounds, ivec2(int(mark.x)%1024,int(mark.x)/1024),0);
  float margin = 40. * mark.w + 24.;
  vec2 low = box.xy*camera.z+camera.xy-margin;
  vec2 high = box.zw*camera.z+camera.xy+margin;
  if (high.x < 0. || high.y < 0. || low.x > viewport.x || low.y > viewport.y) {
    gl_Position=vec4(2.,2.,0.,1.); return;
  }
  float progress = (clock - mark.y) / max(1., mark.z);
  bool back = style.z > .5;
  if (outcome == 1 && progress > style.w) { progress = 2. * style.w - progress; back = true; }
  // Errors and drops fall off the link after their last point, then fade.
  float fall = (outcome == 2 || outcome == 3) && progress > style.w
    ? clamp((clock - mark.y - mark.z * style.w) / 240., 0., 1.) : 0.;
  float fraction = min(progress, style.w);
  if (style.z > .5) fraction = 1. - fraction;
  if (clock < mark.y || clock >= endFlags.x || header.w < .5 || header.y < 2.) { gl_Position=vec4(2.,2.,0.,1.); return; }
  float distance = clamp(fraction, 0., 1.) * header.z;
  int first = int(header.x), lo = 1, hi = int(header.y) - 1;
  for (int i=0; i<16; i++) {
    if (lo >= hi) break;
    int mid = (lo + hi) / 2;
    if (entry(first + mid).z < distance) lo = mid + 1; else hi = mid;
  }
  vec4 a = entry(first + lo - 1), b = entry(first + lo);
  vec2 tangent = normalize(b.xy - a.xy + vec2(.000001, 0.));
  vec2 point = mix(a.xy, b.xy, clamp((distance-a.z) / max(.000001,b.z-a.z),0.,1.));
  vec2 normal = vec2(-tangent.y,tangent.x);
  vec2 ahead = back ? -tangent : tangent;
  point = point * camera.z + camera.xy + normal * (back ? -2.5 : 2.5);
  if (fall > 0.) {
    point += vec2(ahead.x * 6. * fall, 4. * fall + 22. * fall * fall);
    opacity *= 1. - fall;
    trail *= 1. - fall;
  }
  // State tone: 0 signal, 1 hot (an error near its end, or a drop), 2 retry.
  float left = (style.w - progress) * header.z * camera.z;
  tone = outcome == 1 ? 2. : (outcome == 3 || (outcome == 2 && left <= 36.)) ? 1. : 0.;
  float behind = trail + radius + 1., front = radius + 1.;
  local = vec2(corner.x < 0. ? -behind : front, corner.y * (radius + 1.));
  point += ahead * local.x + normal * local.y;
  screen = point;
  gl_Position = vec4(point.x / viewport.x * 2. - 1., 1. - point.y / viewport.y * 2., 0., 1.);
}`;
const fragment = `#version 300 es
precision highp float;
in vec2 local;
in vec2 screen;
flat in float radius;
flat in float trail;
flat in int kind;
flat in float tone;
flat in float opacity;
uniform vec3 signalColor;
uniform vec3 failColor;
uniform vec3 retryColor;
uniform vec4 occluder;
out vec4 color;
void main() {
  if(radius<.0001) discard;
  if(occluder.z>0. && all(greaterThan(screen,occluder.xy)) && all(lessThan(screen,occluder.xy+occluder.zw))) discard;
  float aa=.75, alpha;
  if(kind==4) {
    float x=local.x-clamp(floor(local.x/5.+.5),-2.,0.)*5.;
    alpha=1.-smoothstep(radius-aa,radius+aa,length(vec2(x,local.y)));
  } else {
    float head=kind==1
      ? 1.-smoothstep(.8-aa,.8+aa,abs(length(local)-radius*.62))
      : 1.-smoothstep(radius-aa,radius+aa,length(local));
    float u=clamp(-local.x/max(trail,.001),0.,1.);
    float width=radius*.8*(1.-u);
    float tail=local.x<=0. && trail>0. ? (1.-smoothstep(width-aa,width+aa,abs(local.y)))*(1.-u)*(1.-u)*.6 : 0.;
    alpha=max(head,tail);
  }
  alpha*=opacity;
  vec3 ink=tone>1.5 ? retryColor : tone>.5 ? failColor : signalColor;
  color=vec4(ink*alpha,alpha);
}`;

export async function trafficGl(gl: WebGL2RenderingContext) {
  const streams = await streamGl(gl);
  const program = await glProgram(gl, vertex, fragment),
    vao = gl.createVertexArray(),
    buffer = gl.createBuffer(),
    texture = gl.createTexture(),
    bounds = gl.createTexture();
  if (!program || !vao || !buffer || !texture || !bounds)
    throw new Error("Traffic renderer is not available.");
  gl.bindVertexArray(vao);
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ARRAY_BUFFER, PULSE_CAPACITY * PULSE_FLOATS * 4, gl.DYNAMIC_DRAW);
  for (let index = 0; index < 3; index++) {
    gl.enableVertexAttribArray(index);
    gl.vertexAttribPointer(index, 4, gl.FLOAT, false, PULSE_FLOATS * 4, index * 16);
    gl.vertexAttribDivisor(index, 1);
  }
  gl.bindVertexArray(null);
  const uniform = (name: string) => gl.getUniformLocation(program, name);
  const locations = {
    traces: uniform("traces"),
    bounds: uniform("bounds"),
    streamState: uniform("streamState"),
    viewport: uniform("viewport"),
    camera: uniform("camera"),
    clock: uniform("clock"),
    signal: uniform("signalColor"),
    fail: uniform("failColor"),
    retry: uniform("retryColor"),
    occluder: uniform("occluder"),
  };
  const visibility = new PulseVisibility();
  let revision = -1,
    traceRevision = -1,
    traceFloats = 0,
    boundFloats = 0;
  const uploadRows = (data: Float32Array, versions: Float64Array) => {
    for (let row = 0; row < versions.length; row++) {
      if ((versions[row] ?? 0) <= traceRevision) continue;
      const start = row;
      while ((versions[row + 1] ?? 0) > traceRevision && row + 1 < versions.length) row++;
      gl.texSubImage2D(
        gl.TEXTURE_2D,
        0,
        0,
        start,
        TRACE_TEXTURE_WIDTH,
        row - start + 1,
        gl.RGBA,
        gl.FLOAT,
        data,
        start * TRACE_TEXTURE_WIDTH * 4,
      );
    }
  };
  let retainedColors: BoardColors | undefined;
  const color = (location: WebGLUniformLocation | null, css: string) => {
    const rgba = boardColor(css);
    gl.uniform3f(location, rgba[0], rgba[1], rgba[2]);
  };
  return {
    draw(
      traffic: Traffic,
      camera: Camera,
      width: number,
      height: number,
      colors: BoardColors,
      density = 1,
      streamThreshold = 1,
    ) {
      if (!traffic.traces.count) return;
      traffic.streams.update(traffic, camera.zoom, streamThreshold);
      streams.prepare(traffic);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      if (traceRevision !== traffic.traces.revision) {
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        if (traceFloats !== traffic.traces.data.length) {
          gl.texImage2D(
            gl.TEXTURE_2D,
            0,
            gl.RGBA32F,
            TRACE_TEXTURE_WIDTH,
            traffic.traces.data.length / (TRACE_TEXTURE_WIDTH * 4),
            0,
            gl.RGBA,
            gl.FLOAT,
            traffic.traces.data,
          );
          traceFloats = traffic.traces.data.length;
        } else uploadRows(traffic.traces.data, traffic.traces.dataRows);
        gl.activeTexture(gl.TEXTURE3);
        gl.bindTexture(gl.TEXTURE_2D, bounds);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        if (boundFloats !== traffic.traces.bounds.length) {
          gl.texImage2D(
            gl.TEXTURE_2D,
            0,
            gl.RGBA32F,
            TRACE_TEXTURE_WIDTH,
            traffic.traces.bounds.length / (TRACE_TEXTURE_WIDTH * 4),
            0,
            gl.RGBA,
            gl.FLOAT,
            traffic.traces.bounds,
          );
          boundFloats = traffic.traces.bounds.length;
        } else uploadRows(traffic.traces.bounds, traffic.traces.boundsRows);
        traceRevision = traffic.traces.revision;
      }
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.CULL_FACE);
      gl.disable(gl.STENCIL_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.colorMask(true, true, true, true);
      // Streams first: discrete marks stay on top of the moving dash.
      streams.draw(traffic, camera, width, height, colors);
      gl.useProgram(program);
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      visibility.update(traffic, camera, width, height, density);
      if (revision !== visibility.revision) {
        if (visibility.count)
          gl.bufferSubData(gl.ARRAY_BUFFER, 0, visibility.data, 0, visibility.count * PULSE_FLOATS);
        revision = visibility.revision;
      }
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, bounds);
      gl.uniform1i(locations.traces, 0);
      gl.uniform1i(locations.bounds, 3);
      gl.uniform1i(locations.streamState, 4);
      gl.uniform2f(locations.viewport, width, height);
      gl.uniform3f(locations.camera, camera.x, camera.y, camera.zoom);
      gl.uniform1f(locations.clock, traffic.now);
      const [ox, oy, ow, oh] = traffic.occluder;
      gl.uniform4f(
        locations.occluder,
        ox * camera.zoom + camera.x,
        oy * camera.zoom + camera.y,
        ow * camera.zoom,
        oh * camera.zoom,
      );
      if (retainedColors !== colors) {
        color(locations.signal, colors.signal);
        color(locations.fail, colors.hot);
        color(locations.retry, colors.warn);
        retainedColors = colors;
      }
      if (visibility.count) gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, visibility.count);
      gl.bindVertexArray(null);
    },
    destroy() {
      streams.destroy();
      gl.deleteTexture(texture);
      gl.deleteTexture(bounds);
      gl.deleteBuffer(buffer);
      gl.deleteVertexArray(vao);
      gl.deleteProgram(program);
    },
  };
}
