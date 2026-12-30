import type { BoardRenderer } from "./canvas";
import { ATLAS_SIZE, textRasterScale } from "./gl-atlas";
import { groundDots } from "./gl-dots";
import { glProgram } from "./gl-program";
import { DrawingBuffer } from "./gl-resize";
import { SceneBuffer } from "./gl-scene";
import { sceneFragment, sceneVertex } from "./gl-shaders";
import { fastGraphics } from "./graphics-speed";
import { STATE_TEXELS, STATE_WIDTH } from "./node-state";
import type { Primitive } from "./scene";
import { sceneGeneration } from "./scene-cache";
import { boardTones } from "./tones";
import { trafficGl } from "./traffic-gl";

export const WEBGL_OPTIONS: WebGLContextAttributes = {
  alpha: false,
  // Shape edges use shader coverage; multisampling duplicates the raster work.
  antialias: false,
  depth: false,
  stencil: false,
  premultipliedAlpha: true,
  powerPreference: "high-performance",
};

/** The WebGL renderer, or an error when `measure` finds that WebGL is slow here. */
export async function measuredWebgl(measure: boolean): Promise<BoardRenderer> {
  const canvas = document.createElement("canvas");
  const gl = canvas.getContext("webgl2", WEBGL_OPTIONS);
  if (measure && gl && !(await fastGraphics(gl))) throw new Error("WebGL is too slow here.");
  return webglRenderer(canvas);
}

/** One retained scene draw and one pulse draw. The grid removes cells outside the camera. */
export function webglRenderer<Surface extends HTMLCanvasElement | OffscreenCanvas>(
  canvas: Surface,
): Promise<BoardRenderer<Surface>>;
export async function webglRenderer(
  canvas: HTMLCanvasElement | OffscreenCanvas,
): Promise<BoardRenderer<HTMLCanvasElement | OffscreenCanvas>> {
  const gl =
    typeof OffscreenCanvas !== "undefined" && canvas instanceof OffscreenCanvas
      ? canvas.getContext("webgl2", WEBGL_OPTIONS)
      : (canvas as HTMLCanvasElement).getContext("webgl2", WEBGL_OPTIONS);
  if (!gl) throw new Error("WebGL2 is not available.");
  const program = await glProgram(gl, sceneVertex, sceneFragment);
  const vao = gl.createVertexArray(),
    texture = gl.createTexture(),
    instances = gl.createTexture(),
    visible = gl.createTexture(),
    nodeState = gl.createTexture();
  if (!vao || !instances || !texture || !visible || !nodeState)
    throw new Error("The board GPU buffers are not available.");
  const viewport = gl.getUniformLocation(program, "viewport"),
    cameraUniform = gl.getUniformLocation(program, "camera"),
    atlasUniform = gl.getUniformLocation(program, "atlas");
  const instancesUniform = gl.getUniformLocation(program, "instances"),
    visibleUniform = gl.getUniformLocation(program, "visibleInstances");
  const timeUniform = gl.getUniformLocation(program, "sceneTime"),
    energyUniform = gl.getUniformLocation(program, "energyInk"),
    linkUniform = gl.getUniformLocation(program, "linkHot"),
    meterUniform = gl.getUniformLocation(program, "meterHot"),
    warnUniform = gl.getUniformLocation(program, "meterWarn"),
    maskUniform = gl.getUniformLocation(program, "maskColor"),
    stateUniform = gl.getUniformLocation(program, "nodeState");
  const scene = new SceneBuffer(),
    dots = await groundDots(gl),
    pulses = await trafficGl(gl),
    drawingBuffer = new DrawingBuffer(canvas, gl);
  let retained: Primitive[] | undefined;
  let retainedColors: import("./scene").BoardColors | undefined;
  let retainedGeneration = -1;
  let width = 0,
    height = 0,
    dpr = 1,
    atlasRevision = -1,
    visibleRevision = -1,
    textureFloats = 0,
    stateRows = 0,
    stateRevision = -1,
    stateSource: object | undefined;
  const bind = (unit: number, texture: WebGLTexture, filter: number) => {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  };
  bind(0, texture, gl.LINEAR);
  // Text is rastered near its screen size; mipmaps cover zoom between raster steps.
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAX_LEVEL, 3);
  gl.texStorage2D(gl.TEXTURE_2D, 4, gl.RGBA8, ATLAS_SIZE, ATLAS_SIZE);
  bind(1, instances, gl.NEAREST);
  bind(2, visible, gl.NEAREST);
  bind(6, nodeState, gl.NEAREST);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, STATE_WIDTH, 1, 0, gl.RGBA, gl.FLOAT, null);
  stateRows = 1;
  return {
    canvas,
    get pendingResize() {
      return drawingBuffer.pending;
    },
    resize(w, h, ratio) {
      width = w;
      height = h;
      dpr = ratio;
      drawingBuffer.resize(w, h, ratio);
    },
    draw(primitives, camera, background, traffic, colors, quality, sceneTime = 1e9, states) {
      // Buffer resize and its complete first image happen in this same task.
      if (!drawingBuffer.ready()) return;
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.bindVertexArray(vao);
      gl.useProgram(program);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, instances);
      const generation = sceneGeneration(primitives);
      const textScale = textRasterScale(camera.zoom, dpr);
      if (
        retained !== primitives ||
        retainedGeneration !== generation ||
        scene.textScale !== textScale
      ) {
        scene.build(primitives, textScale);
        if (textureFloats !== scene.data.length) {
          gl.texImage2D(
            gl.TEXTURE_2D,
            0,
            gl.RGBA32F,
            1024,
            Math.ceil(scene.data.length / 4096),
            0,
            gl.RGBA,
            gl.FLOAT,
            scene.data,
          );
          textureFloats = scene.data.length;
        } else {
          for (let row = 0; row < scene.dirtyRows.length; row++) {
            if (!scene.dirtyRows[row]) continue;
            const start = row;
            while (scene.dirtyRows[row + 1]) row++;
            gl.texSubImage2D(
              gl.TEXTURE_2D,
              0,
              0,
              start,
              1024,
              row - start + 1,
              gl.RGBA,
              gl.FLOAT,
              scene.data,
              start * 4096,
            );
          }
        }
        retained = primitives;
        retainedGeneration = generation;
      }
      scene.grid.query(
        -camera.x / camera.zoom,
        -camera.y / camera.zoom,
        width / camera.zoom,
        height / camera.zoom,
      );
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, visible);
      if (visibleRevision !== scene.grid.revision) {
        gl.texImage2D(
          gl.TEXTURE_2D,
          0,
          gl.R32UI,
          1024,
          scene.grid.visible.length / 1024,
          0,
          gl.RED_INTEGER,
          gl.UNSIGNED_INT,
          scene.grid.visible,
        );
        visibleRevision = scene.grid.revision;
      }
      const mask = scene.color(background);
      gl.clearColor(mask[0] ?? 0, mask[1] ?? 0, mask[2] ?? 0, 1);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      if (atlasRevision !== scene.atlas.revision) {
        gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
        const full = scene.atlas.full,
          rect = scene.atlas.take();
        if (full)
          gl.texSubImage2D(
            gl.TEXTURE_2D,
            0,
            0,
            0,
            ATLAS_SIZE,
            ATLAS_SIZE,
            gl.RGBA,
            gl.UNSIGNED_BYTE,
            scene.atlas.canvas,
          );
        else if (rect && rect.w > 0 && rect.h > 0) {
          // Upload only the new labels. The skip values select the same source rectangle.
          gl.pixelStorei(gl.UNPACK_SKIP_PIXELS, rect.x);
          gl.pixelStorei(gl.UNPACK_SKIP_ROWS, rect.y);
          gl.texSubImage2D(
            gl.TEXTURE_2D,
            0,
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            gl.RGBA,
            gl.UNSIGNED_BYTE,
            scene.atlas.canvas,
          );
          gl.pixelStorei(gl.UNPACK_SKIP_PIXELS, 0);
          gl.pixelStorei(gl.UNPACK_SKIP_ROWS, 0);
        }
        gl.generateMipmap(gl.TEXTURE_2D);
        atlasRevision = scene.atlas.revision;
      }
      gl.activeTexture(gl.TEXTURE6);
      gl.bindTexture(gl.TEXTURE_2D, nodeState);
      if (states && (states !== stateSource || states.revision !== stateRevision)) {
        const rows = Math.max(1, Math.ceil((states.slots * STATE_TEXELS) / STATE_WIDTH));
        if (rows > stateRows) {
          stateRows = 2 ** Math.ceil(Math.log2(rows));
          gl.texImage2D(
            gl.TEXTURE_2D,
            0,
            gl.RGBA32F,
            STATE_WIDTH,
            stateRows,
            0,
            gl.RGBA,
            gl.FLOAT,
            null,
          );
        }
        const floats = rows * STATE_WIDTH * 4;
        if (states.data.length >= floats)
          gl.texSubImage2D(
            gl.TEXTURE_2D,
            0,
            0,
            0,
            STATE_WIDTH,
            rows,
            gl.RGBA,
            gl.FLOAT,
            states.data,
            0,
          );
        else {
          const padded = new Float32Array(floats);
          padded.set(states.data);
          gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, STATE_WIDTH, rows, gl.RGBA, gl.FLOAT, padded);
        }
        stateSource = states;
        stateRevision = states.revision;
      }
      gl.uniform1i(stateUniform, 6);
      gl.uniform1i(atlasUniform, 0);
      gl.uniform1i(instancesUniform, 1);
      gl.uniform1i(visibleUniform, 2);
      gl.uniform2f(viewport, width, height);
      gl.uniform3f(cameraUniform, camera.x, camera.y, camera.zoom);
      gl.uniform1f(timeUniform, sceneTime);
      if (colors && colors !== retainedColors) {
        const energy = scene.color(colors.signal),
          link = scene.color(colors.copperHot),
          meter = scene.color(colors.hot),
          warn = scene.color(colors.warn),
          maskColor = scene.color(colors.mask);
        gl.uniform3f(energyUniform, energy[0] ?? 0, energy[1] ?? 0, energy[2] ?? 0);
        gl.uniform3f(linkUniform, link[0] ?? 0, link[1] ?? 0, link[2] ?? 0);
        gl.uniform3f(meterUniform, meter[0] ?? 0, meter[1] ?? 0, meter[2] ?? 0);
        gl.uniform3f(warnUniform, warn[0] ?? 0, warn[1] ?? 0, warn[2] ?? 0);
        gl.uniform3f(maskUniform, maskColor[0] ?? 0, maskColor[1] ?? 0, maskColor[2] ?? 0);
        retainedColors = colors;
      }
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.CULL_FACE);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.STENCIL_TEST);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      if (colors) {
        // Ground dots under the scene. The scene program and its textures stay bound.
        dots.draw(camera, boardTones(colors).grid, dpr);
        gl.useProgram(program);
        gl.bindVertexArray(vao);
      }
      if (scene.grid.count) gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, scene.grid.count);
      gl.bindVertexArray(null);
      if (traffic && colors)
        pulses.draw(
          traffic,
          camera,
          width,
          height,
          colors,
          quality?.density,
          quality?.streamThreshold,
        );
      drawingBuffer.didDraw();
    },
    destroy() {
      drawingBuffer.destroy();
      dots.destroy();
      pulses.destroy();
      gl.deleteProgram(program);
      gl.deleteTexture(texture);
      gl.deleteTexture(instances);
      gl.deleteTexture(visible);
      gl.deleteTexture(nodeState);
      gl.deleteVertexArray(vao);
      if ("remove" in canvas) canvas.remove();
    },
  };
}
