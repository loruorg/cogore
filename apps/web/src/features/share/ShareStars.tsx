const starPath = "M8 1.5L9.9 5.6L14.2 6.1L11 9.1L11.9 13.4L8 11.2L4.1 13.4L5 9.1L1.8 6.1L6.1 5.6Z";

/** Three stars, filled up to the count. Decoration: the words say the count. */
export function ShareStars({ count }: { count: number }) {
  return (
    <span className="share-stars" aria-hidden="true">
      {[1, 2, 3].map((index) => (
        <svg key={index} viewBox="0 0 16 16" data-on={index <= count} aria-hidden="true">
          <path d={starPath} />
        </svg>
      ))}
    </span>
  );
}
