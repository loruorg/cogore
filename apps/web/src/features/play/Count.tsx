import { useLayoutEffect, useRef } from "react";

/** True when the OS or the in-app setting asks for reduced motion. */
export function reducedMotion(): boolean {
  if (typeof document === "undefined") return true;
  if (document.documentElement.dataset.reducedMotion === "true") return true;
  return typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/**
 * A number that counts to its new value in 400 ms. The server HTML and the first
 * render hold the final text, so the value is readable with JavaScript or motion off. The
 * count writes the text node directly, so the page does not render again on each frame.
 */
export function Count({
  value,
  format,
  className,
  duration = 400,
  fromValue,
}: {
  value: number | null;
  format: (value: number) => string;
  className?: string;
  duration?: number;
  fromValue?: number;
}) {
  const node = useRef<HTMLSpanElement>(null);
  const shown = useRef<number | null>(fromValue ?? value);
  const formatter = useRef(format);
  formatter.current = format;
  useLayoutEffect(() => {
    const element = node.current;
    const from = shown.current;
    shown.current = value;
    if (!element || value === null || from === null || from === value) return;
    if (duration <= 0 || reducedMotion() || document.hidden || !Number.isFinite(from)) return;
    const text = element.firstChild;
    if (!(text instanceof Text)) return;
    const start = performance.now();
    let frame = 0;
    const step = (now: number) => {
      const progress = Math.min(1, (now - start) / duration);
      const eased = 1 - (1 - progress) ** 3;
      text.nodeValue = formatter.current(from + (value - from) * eased);
      if (progress < 1) frame = requestAnimationFrame(step);
    };
    text.nodeValue = formatter.current(from);
    frame = requestAnimationFrame(step);
    return () => {
      cancelAnimationFrame(frame);
      text.nodeValue = formatter.current(value);
    };
  }, [value, duration]);
  return (
    // data-final holds the end value while the count runs, for tools that read the page.
    <span ref={node} className={className} data-final={value === null ? "" : format(value)}>
      {value === null ? "" : format(value)}
    </span>
  );
}
