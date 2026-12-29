import { amount } from "@cogore/study/drill";
import { isCloze, splitGaps } from "@cogore/study/review";
import { shuffle } from "@cogore/study/session";
import { Fragment } from "react";
import type { Translate } from "../../lib/i18n";
import { Computation } from "../study/lesson/Computation";
import { Pictures } from "./exchange/Pictures";
import type { Face } from "./load";

const Html = ({ html }: { html: string }) => (
  // biome-ignore lint/security/noDangerouslySetInnerHtml: Build-time HTML of our own content (markup.ts escapes it).
  <div dangerouslySetInnerHTML={{ __html: html }} />
);
/** Text of the learner: line breaks stay, and nothing in it is markup. */
function OwnText({ text, open, t }: { text: string; open: boolean; t: Translate }) {
  return (
    <p className="review-own">
      {splitGaps(text).map((part) => {
        if (!part.hidden) return <Fragment key={part.at}>{part.text}</Fragment>;
        return open ? (
          <mark key={part.at}>{part.text}</mark>
        ) : (
          <span className="review-gap" key={part.at}>
            <span className="sr-only">{t("review.gap")}</span>
          </span>
        );
      })}
    </p>
  );
}

export function Front({ face, t }: { face: Face; t: Translate }) {
  if (face.kind === "html") return <Html html={face.front} />;
  if (face.kind === "own")
    return (
      <>
        <OwnText text={face.card.front} open={false} t={t} />
        <Pictures images={face.imported?.images} side="front" t={t} />
      </>
    );
  if (face.kind === "drill") return <DrillFront face={face} t={t} />;
  const { question } = face;
  const options =
    question.kind === "choice" || question.kind === "multi"
      ? question.choices
      : question.kind === "order"
        ? shuffle(question.items.length, question.id).map((i) => question.items[i] ?? "")
        : [];
  return (
    <>
      <Html html={question.prompt} />
      <p className="review-instruction">
        {question.kind === "number" && question.unit
          ? t("drills.answerIn", { unit: question.unit })
          : t(
              question.kind === "order"
                ? "practice.reviewOrder"
                : question.kind === "multi"
                  ? "practice.multi"
                  : question.kind === "choice"
                    ? "practice.choose"
                    : "practice.reviewPrompt",
            )}
      </p>
      {options.length > 0 && (
        <ul className="review-options">
          {options.map((option) => (
            <li key={option}>
              <Html html={option} />
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
function DrillFront({ face, t }: { face: Extract<Face, { kind: "drill" }>; t: Translate }) {
  return (
    <>
      <p>{face.draw.prompt}</p>
      {face.draw.unit && (
        <p className="review-instruction">{t("drills.answerIn", { unit: face.draw.unit })}</p>
      )}
      {face.draw.given.length > 0 && (
        <dl className="review-given">
          {face.draw.given.map(({ label, value, unit }) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd>{amount(value, unit, 6)}</dd>
            </div>
          ))}
        </dl>
      )}
    </>
  );
}

interface BackProps {
  face: Face;
  number(value: number): string;
  t: Translate;
}
export function Back({ face, number, t }: BackProps) {
  if (face.kind === "html") return <Html html={face.back} />;
  if (face.kind === "own")
    return (
      <>
        {isCloze(face.card.front) && <OwnText text={face.card.front} open t={t} />}
        {face.card.back && <p className="review-own">{face.card.back}</p>}
        <Pictures images={face.imported?.images} side="back" t={t} />
      </>
    );
  if (face.kind === "drill") {
    const { answer, unit, steps } = face.draw;
    return (
      <>
        <p>
          <strong>{`${number(answer)} ${unit}`.trim()}</strong>
        </p>
        <ol className="review-steps">
          {steps.map((step) => (
            <li key={step}>{step}</li>
          ))}
        </ol>
      </>
    );
  }
  const { question } = face;
  const answers =
    question.kind === "choice"
      ? [question.choices[question.answer] ?? ""]
      : question.kind === "multi"
        ? question.answers.map((index) => question.choices[index] ?? "")
        : question.kind === "order"
          ? question.items
          : [];
  const List = question.kind === "order" ? "ol" : "ul";
  return (
    <>
      {question.kind === "number" ? (
        <p>
          <strong>{`${number(question.answer)} ${question.unit}`.trim()}</strong>
        </p>
      ) : (
        <List className="review-answers">
          {answers.map((answer) => (
            <li key={answer}>
              <Html html={answer} />
            </li>
          ))}
        </List>
      )}
      <Html html={question.why} />
      {question.kind === "number" && question.calculation && (
        <Computation label={t("study.computed")} line={question.calculation} />
      )}
    </>
  );
}
