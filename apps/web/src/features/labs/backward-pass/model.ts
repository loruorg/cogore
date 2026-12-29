export const target = 2;
export function pass(x: number, w: number) {
  const square = x * x,
    product = w * x,
    y = square + product;
  const dy = y - target,
    loss = dy ** 2 / 2;
  const top = dy * 2 * x,
    bottom = dy * w;
  return { square, product, y, loss, dy, top, bottom, dx: top + bottom, dw: dy * x };
}
