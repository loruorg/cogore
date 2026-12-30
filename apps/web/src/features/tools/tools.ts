import {
  checkpoint,
  inferenceCost,
  kvCache,
  parameters,
  scaling,
  trainingCost,
  trainingMemory,
  vram,
} from "./llm";
import { requests } from "./systems";
import type { Tool } from "./tool";

export const TOOLS_PATH = "/tools";
/** Every calculator, in the order of the index. */
export const tools: readonly Tool[] = [
  vram,
  kvCache,
  trainingCost,
  inferenceCost,
  parameters,
  scaling,
  trainingMemory,
  checkpoint,
  requests,
];
export const toolPath = (tool: Pick<Tool, "id">): string => `${TOOLS_PATH}/${tool.id}`;
