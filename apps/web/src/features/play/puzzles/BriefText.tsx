import { briefParts } from "./tokens";

/** The brief with its numbers as tokens. */
export function BriefText({ text }: { text: string }) {
  let offset = 0;
  return (
    <>
      {briefParts(text).map((part) => {
        const key = offset;
        offset += part.text.length;
        return part.number ? (
          <span className="pz-token" key={key}>
            {part.text}
          </span>
        ) : (
          <span key={key}>{part.text}</span>
        );
      })}
    </>
  );
}
