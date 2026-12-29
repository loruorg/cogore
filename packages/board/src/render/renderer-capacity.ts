/** Canvas can preserve the board when GPU resources are unavailable. */
export class RendererUnavailableError extends Error {}
export class RendererCapacityError extends RendererUnavailableError {}
