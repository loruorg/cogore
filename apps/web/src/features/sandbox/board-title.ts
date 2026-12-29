/** Titles that older versions gave every new board. They are not real names. */
const placeholders = new Set(["", "untitled board"]);

const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short" });

/** "6 Oct" style date for board names. */
export function boardDay(date: Date) {
  return day.format(date);
}

/** A numbered default name, such as "Board 3, 6 Oct". The number is not in use yet. */
export function nextBoardTitle(titles: readonly string[], date = new Date()) {
  const used = new Set(
    titles.flatMap((title) => {
      const match = /^Board (\d+)(?:,|$)/.exec(title.trim());
      return match ? [Number(match[1])] : [];
    }),
  );
  let number = titles.length + 1;
  while (used.has(number)) number++;
  return `Board ${number}, ${boardDay(date)}`;
}

/** The name to show. A board with no real title gets a numbered default. */
export function boardName(title: string, fallbackNumber: number, updatedAt: string) {
  if (!placeholders.has(title.trim().toLowerCase())) return title;
  const date = new Date(updatedAt);
  return Number.isNaN(date.valueOf())
    ? `Board ${fallbackNumber}`
    : `Board ${fallbackNumber}, ${boardDay(date)}`;
}
