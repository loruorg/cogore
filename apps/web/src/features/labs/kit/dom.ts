type Child = Node | string | null | undefined | false;
type Props = Record<string, string | number | boolean | undefined | ((event: Event) => void)>;

function fill<T extends Element>(node: T, props: Props, children: Child[]): T {
  for (const [name, value] of Object.entries(props)) {
    if (value === undefined || value === false) continue;
    if (typeof value === "function") node.addEventListener(name.slice(2).toLowerCase(), value);
    else node.setAttribute(name, value === true ? "" : String(value));
  }
  for (const child of children) if (child) node.append(child);
  return node;
}

/** `h("p", { class: "x" }, "text")`. A prop such as `onclick` takes a listener. */
export const h = <K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Props = {},
  ...children: Child[]
) => fill(document.createElement(tag), props, children);

/** The same for SVG elements. */
export const s = <K extends keyof SVGElementTagNameMap>(
  tag: K,
  props: Props = {},
  ...children: Child[]
) => fill(document.createElementNS("http://www.w3.org/2000/svg", tag), props, children);

export function set(node: Element, props: Record<string, string | number>) {
  for (const [name, value] of Object.entries(props)) node.setAttribute(name, String(value));
}
