import type { BuiltLevel, LevelText, PlayerAnswer, TestReport } from "@cogore/schema";
import { useMemo } from "react";
import { useMessages } from "../../lib/i18n";
import { estimateVerdict } from "./puzzles/EstimateDial";
import { Glyph } from "./puzzles/Glyph";
import { LogAxis } from "./puzzles/LogAxis";
import { OrderWorked } from "./puzzles/OrderWorked";
import { BandStrip, RulerFace } from "./puzzles/Ruler";
import { rulerDomain } from "./puzzles/scale";
import { WorkedTerms } from "./puzzles/WorkedTerms";
import { closestSolution } from "./puzzles/worked";
import "./puzzles.css";

/**
 * Why the answer works: the explanation, the concept card and, for answer
 * levels, the worked answer in the language of the puzzle: log time bars or step lines for
 * Order, the ruler and the worked terms for Estimate, one outcome row per option for Choose.
 * The report shows it for every level; answer levels open it by default.
 */
export function WorkedAnswer({
  level,
  words,
  answer,
  report,
}: {
  level: BuiltLevel;
  words: LevelText;
  answer?: PlayerAnswer | null;
  report: TestReport;
}) {
  const { t } = useMessages();
  const { orderPuzzle: order, estimate, choose } = level.spec;
  const domain = useMemo(
    () => (estimate ? rulerDomain(estimate.answer, level.spec.id, estimate.unit) : null),
    [estimate, level.spec.id],
  );
  const shownOrder =
    order && answer?.type === "order"
      ? report.pass
        ? answer.steps
        : closestSolution(order, answer.steps)
      : (order?.solution ?? []);
  return (
    <div className="pz-report">
      <p>{words.explanation}</p>
      {words.concept_card && <p className="report-concept">{words.concept_card}</p>}
      {order && <OrderWorked puzzle={order} words={words} order={shownOrder} t={t} />}
      {estimate && domain && (
        <>
          {answer?.type === "estimate" && Number.isFinite(answer.value) && (
            <div className="pz-report-ruler">
              <p className="pz-verdict" data-pass={report.pass ? "true" : "false"}>
                <Glyph name={report.pass ? "pass" : "fail"} />
                {estimateVerdict(answer.value, estimate.answer, estimate.bands, report.pass, t)}
              </p>
              <div className="pz-ruler" data-still="true">
                <div className="pz-scale">
                  <RulerFace
                    domain={domain}
                    unit={estimate.unit}
                    value={answer.value}
                    check={{ answer: estimate.answer, bands: estimate.bands, pass: report.pass }}
                    t={t}
                  />
                </div>
                <LogAxis domain={domain} unit={estimate.unit} />
                <BandStrip
                  value={answer.value}
                  answer={estimate.answer}
                  bands={estimate.bands}
                  pass={report.pass}
                />
              </div>
            </div>
          )}
          <WorkedTerms steps={estimate.worked} words={words} t={t} />
        </>
      )}
      {choose && (
        <ul className="pz-outcomes">
          {choose.options.map((option) => {
            const right = option === choose.correct;
            const picked = answer?.type === "choose" && answer.option === option;
            return (
              <li
                key={option}
                data-pass={right ? "true" : "false"}
                data-picked={picked || undefined}
              >
                <Glyph name={right ? "pass" : "fail"} />
                <span className="pz-outcomes-body">
                  <span className="pz-outcomes-title">
                    {words.options?.[option] ?? t("report.option")}
                    {picked && <span className="pz-tag">{t("play.choosePick")}</span>}
                  </span>
                  <span className="pz-outcomes-text">
                    {words.worked[choose.simulate[option]?.reasonKey ?? ""] ?? ""}
                  </span>
                </span>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
