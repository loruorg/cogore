import en from "../../../../../packages/i18n/messages/en.json" with { type: "json" };

/** Both the caption and the voice use the same question about the work. */
export function interviewText(
  lesson: string,
  question: { id: string; prompt: string; followUps: readonly string[] },
) {
  const id = `${lesson}/${question.id}`;
  const prompt =
    id === "how-lab-interviews-work/why-this-level"
      ? en["interview.say.impact"]
      : id === "environment-quality-control/approve-or-block"
        ? en["interview.say.quality"]
        : question.prompt;
  const followUps = question.followUps.map((text, index) =>
    id === "secure-model-weights/protect-weights" && index === 0 ? en["interview.say.demo"] : text,
  );
  return { prompt, followUps };
}
