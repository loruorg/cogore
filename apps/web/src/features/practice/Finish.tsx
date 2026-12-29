import { chestXp } from "@cogore/study/game";
import { useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import type { Translate } from "../../lib/i18n";
import type { GameSnapshot } from "../../state/game";
import { Companion } from "./Companion";
import type { Run, Session } from "./session";

function Earned({ xp, t }: { xp: number; t: Translate }) {
  const [value, setValue] = useState(xp);
  useEffect(() => {
    if (
      matchMedia("(prefers-reduced-motion: reduce)").matches ||
      document.documentElement.dataset.reducedMotion === "true"
    )
      return;
    const start = performance.now();
    let frame: number;
    const count = (now: number) => {
      const part = Math.min(1, Math.max(0, (now - start) / 420));
      setValue(Math.round(xp * (1 - (1 - part) ** 3)));
      if (part < 1) frame = requestAnimationFrame(count);
    };
    const end = () => {
      cancelAnimationFrame(frame);
      setValue(xp);
    };
    frame = requestAnimationFrame(count);
    addEventListener("pointerdown", end);
    addEventListener("keydown", end);
    return () => {
      cancelAnimationFrame(frame);
      removeEventListener("pointerdown", end);
      removeEventListener("keydown", end);
    };
  }, [xp]);
  return <p className="practice-xp game-part tabular">+{t("game.xp", { count: value })}</p>;
}

export function Finish({
  run,
  game,
  next,
  t,
}: {
  run: Run;
  game: GameSnapshot;
  next: Session["next"];
  t: Translate;
}) {
  const link = useRef<HTMLAnchorElement>(null);
  const { progress, entries, xp } = run;
  const seconds = Math.round(progress.ms / 1000);
  useEffect(() => {
    scrollTo(0, 0);
    link.current?.focus({ preventScroll: true });
  }, []);
  return (
    <section className="practice-finish">
      <Companion state="win" />
      <h1>{t(progress.attempts === entries.length ? "practice.perfect" : "practice.done")}</h1>
      <Earned xp={xp} t={t} />
      <dl className="practice-stats">
        <div>
          <dt>{t("practice.accuracy")}</dt>
          <dd>
            {progress.firstRight}/{entries.length}
          </dd>
        </div>
        <div>
          <dt>{t("practice.time")}</dt>
          <dd>
            {Math.floor(seconds / 60)}:{String(seconds % 60).padStart(2, "0")}
          </dd>
        </div>
        <div>
          <dt>{t("practice.best")}</dt>
          <dd>{progress.longest}</dd>
        </div>
      </dl>
      <div className="game-part practice-goal">
        <div>
          <strong>{t("game.goal")}</strong>
          <span>{t("game.goalOf", { now: game.today.xp, goal: game.goal })}</span>
        </div>
        <div className="practice-bar" data-earned={game.goalDone}>
          <span style={{ transform: `scaleX(${Math.min(1, game.today.xp / game.goal)})` }} />
        </div>
        <div>
          <span>
            {t(game.streak.days === 1 ? "game.streakOne" : "game.streak", {
              count: game.streak.days,
            })}
          </span>
          <span>{t("game.level", { level: game.level.level })}</span>
        </div>
        <h2>{t("game.quests")}</h2>
        {game.quests.map((q) => (
          <div key={q.id}>
            <span>{t(`game.quest.${q.id}`)}</span>
            <span className="tabular">
              {q.done && <Icon name="pass" />}
              {q.now}/{q.goal}
            </span>
          </div>
        ))}
        {!!game.today.chest && <strong>{t("game.chestOpen", { count: chestXp })}</strong>}
      </div>
      {next && (
        <p>
          {t("practice.next")}
          <strong>{next.title}</strong>
        </p>
      )}
      <a className="btn btn-primary btn-lg" href={next?.href ?? "/paths"} ref={link}>
        {t("practice.continue")}
        <Icon name="forward" />
      </a>
    </section>
  );
}
