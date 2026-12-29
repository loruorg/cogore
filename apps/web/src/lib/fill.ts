/** Fills `{name}` placeholders of a template that the server already translated. */
export const fill = (template: string, values: Record<string, string | number>) =>
  template.replace(/\{([a-zA-Z][a-zA-Z0-9_]*)\}/g, (whole, name: string) =>
    Object.hasOwn(values, name) ? String(values[name]) : whole,
  );
