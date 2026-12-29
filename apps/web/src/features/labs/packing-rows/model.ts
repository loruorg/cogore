export const documents = [7, 6, 2, 1];
export const capacity = 8;

export function pack(order: readonly number[], isolate: boolean) {
  const rows: number[][] = [[]];
  for (const id of order) {
    const size = documents[id] ?? 0;
    let row = rows[rows.length - 1] ?? [];
    if (row.length + size > capacity) {
      row = [];
      rows.push(row);
    }
    for (let i = 0; i < size; i++) row.push(id);
  }
  let leaks = 0;
  const masks = rows.map((row) =>
    row.map((query, i) =>
      row.map((key, j) => {
        if (j > i) return 0;
        if (query === key) return 1;
        if (isolate) return 0;
        leaks++;
        return 2;
      }),
    ),
  );
  const padding = rows.reduce((sum, row) => sum + capacity - row.length, 0);
  return { rows, masks, leaks, padding };
}
