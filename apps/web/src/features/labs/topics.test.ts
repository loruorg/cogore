import { describe, expect, it } from "vitest";
import { labs } from "./registry";
import { labTopic } from "./topics";

describe("lab topics", () => {
  it("gives each lab its own topic", () => {
    const topics = labs.map(({ id }) => labTopic(id));
    expect(new Set(topics).size).toBe(labs.length);
    for (const topic of topics) expect(topic.length, topic).toBeLessThanOrEqual(51);
  });
});
