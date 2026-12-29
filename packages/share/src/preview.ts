const namespace = "http://www.w3.org/2000/svg";
const number = "[+-]?(?:[0-9]+(?:\\.[0-9]*)?|\\.[0-9]+)(?:[eE][+-]?[0-9]+)?";
const numeric = new RegExp(`^${number}$`);
const matrix = new RegExp(`^matrix\\(${number}(?:[ ,]+${number}){5}\\)$`);
const identifier = /^[A-Za-z][A-Za-z0-9_-]{0,63}$/;
const colors = /^(?:none|#[0-9a-fA-F]{6})$/;
const attributes: Record<string, ReadonlySet<string>> = {
  svg: new Set(["xmlns", "width", "height", "viewBox"]),
  defs: new Set(),
  clipPath: new Set(["id"]),
  g: new Set(["transform", "clip-path", "opacity"]),
  path: new Set([
    "d",
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-width",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
  ]),
};
function safeValue(name: string, value: string): boolean {
  switch (name) {
    case "xmlns":
      return value === namespace;
    case "width":
      return value === "1200";
    case "height":
      return value === "630";
    case "viewBox":
      return value === "0 0 1200 630";
    case "id":
      return identifier.test(value);
    case "d":
      return /^[MmZzLlHhVvCcSsQqTtAa0-9eE+.,\s-]+$/.test(value);
    case "fill":
    case "stroke":
      return colors.test(value);
    case "transform":
      return matrix.test(value);
    case "clip-path":
      return /^url\(#[A-Za-z][A-Za-z0-9_-]{0,63}\)$/.test(value);
    case "fill-rule":
      return value === "nonzero" || value === "evenodd";
    case "stroke-linecap":
      return ["butt", "round", "square"].includes(value);
    case "stroke-linejoin":
      return ["miter", "round", "bevel"].includes(value);
    case "stroke-dasharray":
      return value.split(/[ ,]+/).every((part) => numeric.test(part));
    default:
      return numeric.test(value) && Number.isFinite(Number(value));
  }
}

/** Accept only the exact outlined drawing subset emitted by the local card renderer. */
export function checkedPreview(svg: string): string {
  if (svg.length > 4_000_000) throw Error("The preview is too large.");
  if (/<[!?]/.test(svg)) throw Error("The preview contains unsupported XML data.");
  const document = new DOMParser().parseFromString(svg, "image/svg+xml");
  if (document.querySelector("parsererror") || document.documentElement.localName !== "svg")
    throw Error("The preview is invalid.");
  const clips = new Set<string>(),
    references: string[] = [];
  for (const node of document.querySelectorAll("*")) {
    const allowed = attributes[node.localName];
    if (
      !allowed ||
      node.namespaceURI !== namespace ||
      (node.localName === "svg" && node !== document.documentElement)
    )
      throw Error("The preview contains unsupported drawing data.");
    if (
      Array.from(node.childNodes).some(
        (child) => child.nodeType !== 1 && (child.nodeType !== 3 || child.textContent?.trim()),
      )
    )
      throw Error("The preview contains unsupported content.");
    for (const attribute of node.attributes) {
      if (
        !allowed.has(attribute.name) ||
        !safeValue(attribute.name, attribute.value) ||
        (attribute.namespaceURI !== null &&
          !(
            attribute.name === "xmlns" && attribute.namespaceURI === "http://www.w3.org/2000/xmlns/"
          ))
      )
        throw Error("The preview contains an unsupported drawing attribute.");
      if (attribute.name === "id") {
        if (clips.has(attribute.value)) throw Error("The preview contains duplicate paths.");
        clips.add(attribute.value);
      }
      if (attribute.name === "clip-path") references.push(attribute.value.slice(5, -1));
    }
  }
  if (references.some((id) => !clips.has(id)))
    throw Error("The preview contains an unknown clip path.");
  if (
    document.documentElement.getAttribute("width") !== "1200" ||
    document.documentElement.getAttribute("height") !== "630"
  )
    throw Error("The preview dimensions are invalid.");
  document.documentElement.setAttribute("viewBox", "0 0 1200 630");
  return new XMLSerializer().serializeToString(document.documentElement);
}
