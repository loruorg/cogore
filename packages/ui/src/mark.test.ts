import { describe, expect, it } from "vitest";
import { mark, markFrame, restPose, smallMark } from "./mark";

describe("Jay geometry", () => {
  it("uses the same paths on the server and at rest", () => {
    expect(markFrame(restPose)).toEqual(mark);
    expect(markFrame(restPose, true)).toEqual(smallMark);
    expect(smallMark.size).toBe(16);
    expect(mark.size).toBe(96);
    expect(smallMark.head).toContain("A1.45 ");
    expect(mark.head).toContain("A7.5 ");
  });
  it("keeps the eye open through the head path and closes every contour", () => {
    for (const small of [true, false])
      for (const lid of [0, 0.5, 1]) {
        const frame = markFrame({ ...restPose, lid, tilt: 9, turn: -1, wing: 23 }, small);
        expect(frame.head.match(/M/g)).toHaveLength(2);
        for (const path of [frame.head, frame.body, frame.beak, frame.wing, frame.feather]) {
          expect(path).toMatch(/^(M[^MZ]+Z)+$/);
          expect(path).not.toMatch(/NaN|Infinity/);
        }
      }
  });
  it("can look, blink and turn without moving the wing", () => {
    const pose = Object.freeze({ ...restPose, eye: 1, gaze: -1, tilt: -8, lid: 0.4, turn: 0.75 });
    const frame = markFrame(pose);
    expect(frame.head).not.toEqual(mark.head);
    expect(frame.beak).not.toEqual(mark.beak);
    expect(frame.body).toEqual(mark.body);
    expect(frame.wing).toEqual(mark.wing);
    expect(markFrame(pose)).toEqual(frame);
  });
});
