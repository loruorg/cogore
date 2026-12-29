export const source = "Run 7 lost a node on rack 3 at noon";
export const documents = [
  "Run 7 lost a node on rack 8 at noon",
  "Run 2 hit a disk error at noon last week",
];
export const bands = [1, 2, 4, 8, 16, 32];
export function similarity(a: string, b: string) {
  const words = (text: string) => new Set(text.toLowerCase().split(/\s+/).filter(Boolean));
  const left = words(a),
    right = words(b);
  const union = new Set([...left, ...right]).size;
  return union ? (left.size + right.size - union) / union : 1;
}
/** Independent MinHash rows. All rows must match in at least one band. */
export const probability = (s: number, b: number) => 1 - (1 - s ** (32 / b)) ** b;
export const midpoint = (b: number) => (1 - 0.5 ** (1 / b)) ** (b / 32);
export const scores = documents.map((doc) => similarity(source, doc));
