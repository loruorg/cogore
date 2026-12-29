/** Each local renderer process keeps its existing 100-card bound. */
export async function renderPageImageBatches(entries, renderBatch) {
  if (!Array.isArray(entries) || entries.length === 0)
    throw new Error("The page image input set is empty.");
  const ids = entries.map(([id]) => id);
  if (
    ids.some((id) => typeof id !== "string" || !/^[a-z][a-z0-9-]{0,199}$/.test(id)) ||
    new Set(ids).size !== ids.length
  )
    throw new Error("The page image input IDs are invalid or duplicate.");
  const images = {};
  for (let start = 0; start < entries.length; start += 100) {
    const batch = entries.slice(start, start + 100);
    const output = await renderBatch(Object.fromEntries(batch));
    const parsed = JSON.parse(output);
    // The native renderer emits compact JSON. This also rejects duplicate keys.
    if (
      !parsed ||
      Array.isArray(parsed) ||
      typeof parsed !== "object" ||
      JSON.stringify(parsed) !== output.trim()
    )
      throw new Error("The page image output has invalid or duplicate IDs.");
    const expected = batch.map(([id]) => id).sort();
    if (Object.keys(parsed).sort().join("\0") !== expected.join("\0"))
      throw new Error("The page image output IDs do not match the input batch.");
    for (const [id, image] of Object.entries(parsed)) {
      if (Object.hasOwn(images, id)) throw new Error("The page image output ID is duplicate.");
      images[id] = image;
    }
  }
  return images;
}
