/**
 * The memory curve draws itself once, when it comes on the screen. Without this script, and
 * before it runs, the curve is complete. The styles leave it complete with reduced motion.
 */
export function drawMemory(curve: SVGElement) {
  const seen = new IntersectionObserver(
    (entries) => {
      if (!entries.some(({ isIntersecting }) => isIntersecting)) return;
      seen.disconnect();
      curve.dataset.draw = "";
    },
    { threshold: 0.12 },
  );
  seen.observe(curve);
}
