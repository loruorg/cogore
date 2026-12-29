import { drillById, drills, type Tried, weakSpots } from "@cogore/study/drill";
import { useEffect, useState } from "react";
import { useMessages } from "../../lib/i18n";
import { keepRound } from "../practice/round";
import { readTried, saveResult } from "./history";
import { type Result, Round, resumeDrills } from "./Round";
import type { LessonLink } from "./Solution";
import { Summary } from "./Summary";
import { ask, isSet, type Question, round, type SetId, setIds } from "./sets";

type View =
  | { kind: "setup" }
  | { kind: "round"; questions: Question[]; previous: Result[]; key: number }
  | { kind: "summary"; results: Result[] };
const lengths = [5, 10, 20] as const;

/** `lessons` holds the lessons that this build publishes, by ID. */
export default function DrillsApp({ lessons }: { lessons: Record<string, LessonLink> }) {
  const { t } = useMessages();
  const [view, setView] = useState<View>({ kind: "setup" });
  const [set, setSet] = useState<SetId>("mixed");
  const [length, setLength] = useState<number>(5);
  const [tried, setTried] = useState<Tried[]>([]);
  const [ready, setReady] = useState(false);

  const play = (questions: Question[], previous: Result[] = []) =>
    questions.length && setView({ kind: "round", questions, previous, key: Date.now() });
  const start = (from: SetId, history = tried) =>
    play(
      round(
        from,
        length,
        weakSpots(
          drills.map((drill) => drill.id),
          history,
        ),
      ),
    );

  // biome-ignore lint/correctness/useExhaustiveDependencies: Runs once, for the address of the page.
  useEffect(() => {
    setReady(true);
    let open = true;
    const query = new URLSearchParams(location.search);
    const one = drillById(query.get("drill") ?? "");
    const wanted = query.get("set");
    const saved = resumeDrills();
    keepRound("drills");
    if (saved) {
      if (saved.results.length === saved.questions.length)
        setView({ kind: "summary", results: saved.results });
      else play(saved.questions, saved.results);
    } else if (one) play([ask(one), ask(one), ask(one)]);
    else if (isSet(wanted)) setSet(wanted);
    void readTried()
      .then((history) => {
        if (!open) return;
        setTried(history);
        if (history.length && !isSet(wanted)) setSet("weak");
      })
      .catch(() => {});
    return () => {
      open = false;
    };
  }, []);

  if (view.kind === "round")
    return (
      <Round
        key={view.key}
        questions={view.questions}
        previous={view.previous}
        lessonsOf={({ drill }) => drill.lessons.flatMap((id) => lessons[id] ?? [])}
        t={t}
        onAnswer={(result) => {
          const entry = {
            drill: result.question.drill.id,
            correct: result.outcome === "right",
            at: new Date().toISOString(),
          };
          setTried((history) => [...history, entry]);
          void saveResult(result).catch(() => {});
        }}
        onEnd={(results) => {
          keepRound("drills");
          setView(results.length ? { kind: "summary", results } : { kind: "setup" });
        }}
      />
    );
  if (view.kind === "summary")
    return (
      <Summary
        results={view.results}
        t={t}
        onRetry={(misses) => play(misses.map((result) => ask(result.question.drill)))}
        onNew={() => start(set)}
        onChoose={() => setView({ kind: "setup" })}
      />
    );
  return (
    <form
      className="drill-setup"
      onSubmit={(event) => {
        event.preventDefault();
        start(set);
      }}
    >
      <fieldset className="drill-sets">
        <legend>{t("drills.choose")}</legend>
        {setIds.map((id) => {
          const closed = id === "weak" && !tried.length;
          return (
            <label key={id} data-closed={closed || undefined}>
              <input
                type="radio"
                name="set"
                value={id}
                checked={set === id}
                disabled={closed}
                onChange={() => setSet(id)}
              />
              <span>
                <strong>{t(`drills.set.${id}`)}</strong>
                <span>
                  {closed
                    ? t("drills.set.weak.first")
                    : t(`drills.set.${id}.about`, { count: drills.length })}
                </span>
              </span>
            </label>
          );
        })}
      </fieldset>
      <div className="drill-go">
        <fieldset className="drill-length">
          <legend>{t("drills.length")}</legend>
          <div>
            {lengths.map((value) => (
              <label key={value}>
                <input
                  type="radio"
                  name="length"
                  value={value}
                  checked={length === value}
                  onChange={() => setLength(value)}
                />
                <span>{value}</span>
              </label>
            ))}
          </div>
        </fieldset>
        <button className="btn btn-primary btn-lg" type="submit" disabled={!ready}>
          {t("drills.start")}
        </button>
      </div>
    </form>
  );
}
