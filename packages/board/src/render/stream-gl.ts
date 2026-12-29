import type { Camera } from "../model/board";
import { boardColor } from "./color";
import { glProgram } from "./gl-program";
import type { BoardColors } from "./scene";
import { StreamVisibility } from "./stream-visibility";
import type { Traffic } from "./traffic";

const vertex = `#version 300 es
precision highp float;
layout(location=0) in vec2 segment;
uniform sampler2D traces;
uniform sampler2D streamState;
uniform sampler2D streamInfo;
uniform vec2 viewport;
uniform vec3 camera;
uniform float flowClock;
out float distanceOnPath;
out float across;
out vec2 screen;
flat out vec4 info;
flat out float blend;
flat out float level;
flat out float seed;
vec4 entry(int i) { return texelFetch(traces,ivec2(i%1024,i/1024),0); }
void main() {
  int link=int(segment.x), segmentIndex=int(segment.y);
  vec4 state=texelFetch(streamState,ivec2(link%1024,link/1024),0);
  info=texelFetch(streamInfo,ivec2(link%1024,link/1024),0);
  blend=mix(state.x,state.y,clamp((flowClock-state.z)/120.,0.,1.));
  level=state.w;
  seed=float(link);
  if(blend<=0.||info.y<=0.||level<-.5) { gl_Position=vec4(2.,2.,0.,1.); return; }
  vec4 header=entry(link);
  if(header.w<.5) { gl_Position=vec4(2.,2.,0.,1.); return; }
  vec4 a=entry(int(header.x)+segmentIndex-1), b=entry(int(header.x)+segmentIndex);
  vec4 line=vec4(a.xy,b.xy), route=vec4(a.z,b.z,float(link),header.z);
  bool end=gl_VertexID==1||gl_VertexID==2||gl_VertexID==4;
  across=(gl_VertexID==2||gl_VertexID==4||gl_VertexID==5)?1.:-1.;
  vec2 tangent=normalize(line.zw-line.xy+vec2(.000001,0.));
  float halfWidth=level<.5 ? 2.5 : 4.5;
  vec2 point=mix(line.xy,line.zw,end?1.:0.)*camera.z+camera.xy;
  // The stream rides the request lane, on the same side as single marks.
  point+=vec2(-tangent.y,tangent.x)*(across*halfWidth+2.5);
  across*=halfWidth;
  // Extend each segment end so a particle trail is not cut at a bend.
  point+=tangent*(end?3.:-3.);
  distanceOnPath=(mix(route.x,route.y,end?1.:0.)+(end?3.:-3.)/camera.z)*camera.z;
  // Every level moves at its measured T(latency), independent of frame rate and load.
  distanceOnPath-=flowClock*route.w/max(1.,info.w)*camera.z;
  screen=point;
  gl_Position=vec4(point.x/viewport.x*2.-1.,1.-point.y/viewport.y*2.,0.,1.);
}`;
const fragment = `#version 300 es
precision highp float;
in float distanceOnPath;
in float across;
in vec2 screen;
flat in vec4 info;
flat in float blend;
flat in float level;
flat in float seed;
uniform vec3 signalColor;
uniform vec4 occluder;
out vec4 color;
float hash(float n) { return fract(sin(n*12.9898+seed*78.233)*43758.5453); }
void main() {
  // Traffic hides under a lifted placement ghost.
  if(occluder.z>0. && all(greaterThan(screen,occluder.xy)) && all(lessThan(screen,occluder.xy+occluder.zw))) discard;
  // Particles: spacing shrinks as the rate grows, so a busy link looks busy.
  float load=clamp(info.y,0.,1.);
  float spacing=level<.5 ? mix(16.,6.,load) : mix(28.,7.,load);
  float radius=level<.5 ? 1.3 : 2.;
  float trail=level<.5 ? 6. : 14.;
  float lane=level<.5 ? .6 : 1.2;
  float alpha=0.;
  float cell=floor(distanceOnPath/spacing);
  for(int k=0;k<3;k++) {
    float c=cell+float(k)-1.;
    // Each particle has its own place in its cell and its own small offset across the lane.
    float head=c*spacing+spacing*(.15+.7*hash(c));
    float side=(hash(c+.5)-.5)*2.*lane;
    float dx=distanceOnPath-head, dy=across-side;
    float dot=1.-smoothstep(radius-.75,radius+.75,length(vec2(dx,dy)));
    float u=clamp(-dx/trail,0.,1.);
    float width=radius*.75*(1.-u);
    float tail=dx<=0. ? (1.-smoothstep(width-.75,width+.75,abs(dy)))*(1.-u)*(1.-u)*.55 : 0.;
    alpha=max(alpha,max(dot,tail));
  }
  alpha*=blend*mix(.75,1.,load);
  color=vec4(signalColor*alpha,alpha);
}`;

/** One draw for all busy trace segments; state and measured input are retained textures. */
export async function streamGl(gl: WebGL2RenderingContext) {
  const program = await glProgram(gl, vertex, fragment);
  const vao = gl.createVertexArray(),
    buffer = gl.createBuffer();
  const state = gl.createTexture(),
    info = gl.createTexture();
  if (!vao || !buffer || !state || !info) throw new Error("Stream buffers are not available.");
  gl.bindVertexArray(vao);
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 8, 0);
  gl.vertexAttribDivisor(0, 1);
  gl.bindVertexArray(null);
  const uniform = (name: string) => gl.getUniformLocation(program, name);
  const locations = {
    state: uniform("streamState"),
    traces: uniform("traces"),
    info: uniform("streamInfo"),
    viewport: uniform("viewport"),
    camera: uniform("camera"),
    clock: uniform("flowClock"),
    signal: uniform("signalColor"),
    occluder: uniform("occluder"),
  };
  const bind = (unit: number, texture: WebGLTexture) => {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, texture);
  };
  for (const [unit, texture] of [
    [4, state],
    [5, info],
  ] as const) {
    bind(unit, texture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 1024, 64, 0, gl.RGBA, gl.FLOAT, null);
  }
  let stateRevision = -1,
    infoRevision = -1,
    addressRevision = -1,
    addressBytes = 0;
  const visible = new StreamVisibility();
  let colors: BoardColors | undefined;
  const paint = (location: WebGLUniformLocation | null, css: string) => {
    const rgba = boardColor(css);
    gl.uniform3f(location, rgba[0], rgba[1], rgba[2]);
  };
  return {
    prepare(traffic: Traffic) {
      const rows = Math.max(1, Math.ceil(traffic.traces.count / 1024));
      bind(4, state);
      if (stateRevision !== traffic.streams.revision) {
        gl.texSubImage2D(
          gl.TEXTURE_2D,
          0,
          0,
          0,
          1024,
          rows,
          gl.RGBA,
          gl.FLOAT,
          traffic.streams.data,
          0,
        );
        stateRevision = traffic.streams.revision;
      }
      bind(5, info);
      if (infoRevision !== traffic.streamRevision) {
        gl.texSubImage2D(
          gl.TEXTURE_2D,
          0,
          0,
          0,
          1024,
          rows,
          gl.RGBA,
          gl.FLOAT,
          traffic.streamData,
          0,
        );
        infoRevision = traffic.streamRevision;
      }
    },
    draw(traffic: Traffic, camera: Camera, width: number, height: number, nextColors: BoardColors) {
      visible.update(traffic, camera, width, height);
      if (addressBytes !== visible.data.byteLength) {
        gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
        gl.bufferData(gl.ARRAY_BUFFER, visible.data.byteLength, gl.DYNAMIC_DRAW);
        addressBytes = visible.data.byteLength;
      }
      if (!visible.count) return;
      if (addressRevision !== visible.revision) {
        gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
        gl.bufferSubData(gl.ARRAY_BUFFER, 0, visible.data, 0, visible.count * 2);
        addressRevision = visible.revision;
      }
      gl.useProgram(program);
      gl.bindVertexArray(vao);
      gl.uniform1i(locations.state, 4);
      gl.uniform1i(locations.traces, 0);
      gl.uniform1i(locations.info, 5);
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
      if (colors !== nextColors) {
        paint(locations.signal, nextColors.signal);
        colors = nextColors;
      }
      gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, visible.count);
      gl.bindVertexArray(null);
    },
    destroy() {
      gl.deleteProgram(program);
      gl.deleteVertexArray(vao);
      gl.deleteBuffer(buffer);
      gl.deleteTexture(state);
      gl.deleteTexture(info);
    },
  };
}
