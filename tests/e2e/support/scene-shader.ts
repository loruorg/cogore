import type { Page } from "@playwright/test";
import { sceneFragment, sceneVertex } from "../../../packages/board/src/render/gl-shaders";

export type ShaderSample = {
  time: number;
  zoom?: number;
  kind?: number;
  geometry?: number[];
  ink?: number[];
  motion: number[];
  row?: number;
  sameAs?: number;
};

/** Run the shipped scene shaders, with readback of vertex outputs and rendered pixels. */
export async function sceneShaderSamples(page: Page, samples: ShaderSample[]) {
  return page.evaluate(
    ({ vertex, fragment, samples }) => {
      const canvas = document.createElement("canvas");
      canvas.width = 640;
      canvas.height = 96;
      document.body.append(canvas);
      const gl = canvas.getContext("webgl2", { antialias: false, preserveDrawingBuffer: true });
      if (!gl) throw new Error("WebGL2 is required for the scene shader proof.");
      const compile = (type: number, source: string) => {
        const shader = gl.createShader(type);
        if (!shader) throw new Error("Shader allocation failed.");
        gl.shaderSource(shader, source);
        gl.compileShader(shader);
        if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS))
          throw new Error(gl.getShaderInfoLog(shader) ?? "Shader compile failed.");
        return shader;
      };
      const program = gl.createProgram();
      if (!program) throw new Error("Program allocation failed.");
      gl.attachShader(program, compile(gl.VERTEX_SHADER, vertex));
      gl.attachShader(program, compile(gl.FRAGMENT_SHADER, fragment));
      gl.transformFeedbackVaryings(program, ["energy", "paint"], gl.INTERLEAVED_ATTRIBS);
      gl.linkProgram(program);
      if (!gl.getProgramParameter(program, gl.LINK_STATUS))
        throw new Error(gl.getProgramInfoLog(program) ?? "Shader link failed.");
      gl.useProgram(program);
      gl.bindVertexArray(gl.createVertexArray());
      const uniform = (name: string) => gl.getUniformLocation(program, name);
      gl.uniform2f(uniform("viewport"), 640, 96);
      gl.uniform3f(uniform("energyInk"), 1, 1, 1);
      gl.uniform3f(uniform("baseBody"), 0.1, 0.2, 0.3);
      gl.uniform3f(uniform("hotBody"), 0.9, 0.6, 0.4);
      gl.uniform3f(uniform("hotInk"), 1, 1, 1);
      const texture = (unit: number) => {
        gl.activeTexture(gl.TEXTURE0 + unit);
        gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      };
      texture(0);
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA,
        1,
        1,
        0,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        new Uint8Array(4),
      );
      gl.uniform1i(uniform("atlas"), 0);
      texture(2);
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.R32UI,
        1024,
        1,
        0,
        gl.RED_INTEGER,
        gl.UNSIGNED_INT,
        new Uint32Array(1024),
      );
      gl.uniform1i(uniform("visibleInstances"), 2);
      texture(1);
      gl.uniform1i(uniform("instances"), 1);
      const feedback = gl.createBuffer();
      gl.bindBuffer(gl.TRANSFORM_FEEDBACK_BUFFER, feedback);
      gl.bufferData(gl.TRANSFORM_FEEDBACK_BUFFER, 6 * 4, gl.STREAM_READ);
      gl.bindBufferBase(gl.TRANSFORM_FEEDBACK_BUFFER, 0, feedback);
      const frames: Uint8Array[] = [];
      return samples.map((sample) => {
        const zoom = sample.zoom ?? 1;
        const data = new Float32Array(4096);
        data.set(sample.geometry ?? [16, 16, 144, 16]);
        data.set([0, 8, 0, sample.kind ?? 2], 4);
        data.set(sample.ink ?? [0.25, 0, 0, 1], 8);
        data.set(sample.motion, 16);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 1024, 1, 0, gl.RGBA, gl.FLOAT, data);
        gl.uniform3f(uniform("camera"), 0, 0, zoom);
        gl.uniform1f(uniform("sceneTime"), sample.time);
        gl.enable(gl.RASTERIZER_DISCARD);
        gl.beginTransformFeedback(gl.POINTS);
        gl.drawArraysInstanced(gl.POINTS, 0, 1, 1);
        gl.endTransformFeedback();
        gl.disable(gl.RASTERIZER_DISCARD);
        const vertexResult = new Float32Array(6);
        gl.getBufferSubData(gl.TRANSFORM_FEEDBACK_BUFFER, 0, vertexResult);
        gl.clearColor(0, 0, 0, 1);
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, 1);
        const pixels = new Uint8Array(640 * 96 * 4);
        gl.readPixels(0, 0, 640, 96, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
        const error = gl.getError();
        if (error !== gl.NO_ERROR) throw new Error(`Scene shader GL error: ${error}`);
        const previous = sample.sameAs === undefined ? undefined : frames[sample.sameAs];
        const difference = previous
          ? pixels.reduce((sum, value, i) => sum + Number(value !== previous[i]), 0)
          : undefined;
        frames.push(pixels);
        const offset = (95 - (sample.row ?? Math.floor(16 * zoom))) * 640 * 4;
        return {
          energy: Array.from(vertexResult.subarray(0, 2)),
          paint: Array.from(vertexResult.subarray(2)),
          row: Array.from(pixels.subarray(offset, offset + 640 * 4)),
          difference,
          image: canvas.toDataURL("image/png").split(",")[1] ?? "",
        };
      });
    },
    { vertex: sceneVertex, fragment: sceneFragment, samples },
  );
}
