import type { BuiltLevel, LevelText, PartSpec, PriceTable } from "@cogore/schema";
import type { ReactNode } from "react";
import { Icon } from "../../components/Icon";
import { useMessages } from "../../lib/i18n";
import { AnswerStage } from "./AnswerStage";
import { Coach } from "./Coach";
import { Brief, MissionCard } from "./Mission";
import { PlaySound } from "./PlaySound";
import { initialAnswer } from "./PuzzleAnswer";
import { coachCause, hasSituation, Situation } from "./Situation";
import { trayCost } from "./situation-data";
import { Tray } from "./Tray";
import { tutorials } from "./tutorials";

const noChange = () => {};

const noApi = { current: null };
const noSteps: ReadonlySet<string> = new Set();

/** The top bar title: the short place ("1 / 41") for the eye, the full place for readers. */
export function PlayTitle({
  title,
  where,
  position,
}: {
  title: string;
  where: string;
  position?: string | undefined;
}) {
  return (
    <div className="game-title">
      <span className="play-where" aria-hidden="true">
        {position ?? where}
      </span>
      <h1>
        <span className="game-title-text">{title}</span>
      </h1>
      <span className="sr-only">{where}</span>
    </div>
  );
}

/**
 * The play screen before the live board is ready, and with JavaScript off: the same layout
 * as the live screen, with the title, the objective, the situation, the goals, the coach of a
 * guided level, the board picture and the dock. The full brief and the limits show with
 * JavaScript off. It shows no loading text.
 */
export function PlayShell({
  level,
  words,
  where,
  position,
  catalog,
  prices,
  error,
  suggestedParts,
  children,
}: {
  level: BuiltLevel;
  words: LevelText;
  where: string;
  position?: string | undefined;
  catalog: PartSpec[];
  prices: PriceTable;
  error: string;
  suggestedParts?: string[] | undefined;
  children?: ReactNode;
}) {
  const { t } = useMessages();
  const answer = initialAnswer(level);
  const boardLevel = !answer;
  const trayParts =
    level.spec.type === "tune"
      ? []
      : suggestedParts?.length
        ? suggestedParts
        : level.spec.limits.allowedParts;
  const tutorial = tutorials[level.spec.id];
  const situation =
    boardLevel && hasSituation(level) ? (
      <Situation
        level={level}
        board={level.spec.given}
        catalog={catalog}
        prices={prices}
        report={null}
        budget={level.spec.limits.budgetUsdPerMonth}
      />
    ) : null;
  return (
    <section
      className={`game ${boardLevel ? "game-board" : "game-answer"}`}
      data-static="true"
      data-guided={tutorial ? "place" : undefined}
      data-brief={boardLevel && !tutorial ? "open" : undefined}
    >
      <header className="game-top">
        <a className="play-back" href={`/map#${level.spec.id}`} aria-label={t("play.backToLevels")}>
          <Icon name="back" />
        </a>
        <PlayTitle title={words.title} where={where} position={position} />
        <div className="game-actions" inert>
          <PlaySound />
          {boardLevel && (
            <>
              <button className="board-icon" type="button" disabled data-idle tabIndex={-1}>
                <Icon name="undo" />
              </button>
              <button className="board-icon" type="button" disabled data-idle tabIndex={-1}>
                <Icon name="redo" />
              </button>
            </>
          )}
          <button className="btn btn-text play-hint-button" type="button" tabIndex={-1}>
            <Icon name="hint" />
            <span className="play-hint-label">{t("play.hint")}</span>
          </button>
          <button className="board-icon play-more" type="button" tabIndex={-1}>
            <Icon name="more" />
          </button>
        </div>
      </header>
      {boardLevel ? (
        <>
          <div className="game-stage">
            {children ? <div className="play-static-board">{children}</div> : null}
          </div>
          <div className="game-hud">
            <div className="hud-start">
              <MissionCard
                words={words}
                level={level}
                report={null}
                testing={false}
                open={false}
                details={null}
                situation={situation}
              >
                {/* Wide screens and JavaScript off show the full brief (play.css). */}
                <div className="mission mission-details mission-static">
                  <Brief level={level} words={words} catalog={catalog} noscript />
                </div>
              </MissionCard>
              {tutorial && (
                <div className="coach-static">
                  <Coach
                    tutorial={tutorial}
                    done={noSteps}
                    guide={false}
                    cause={coachCause(level, catalog, t)}
                  />
                </div>
              )}
            </div>
            <span className="play-zoom" aria-hidden="true">
              <button className="board-icon" type="button" tabIndex={-1}>
                <Icon name="plus" />
              </button>
              <span className="play-zoom-value" />
              <button className="board-icon" type="button" tabIndex={-1}>
                <Icon name="minus" />
              </button>
              <button className="board-icon" type="button" tabIndex={-1}>
                <Icon name="fit" />
              </button>
            </span>
          </div>
        </>
      ) : (
        <div className="game-stage">
          <noscript>
            <p className="mission-noscript answer-noscript">{t("play.noscript")}</p>
          </noscript>
          {/* The same stage as live, so the question, the cards and the field show at once. */}
          <AnswerStage
            level={level}
            words={words}
            catalog={catalog}
            answer={answer}
            change={noChange}
            disabled
            announce={noChange}
            hint={null}
            showGoals={answer?.type === "choose"}
            report={null}
            testing={false}
            output={null}
          />
        </div>
      )}
      <div className="play-foot">
        {tutorial && boardLevel && (
          <div className="coach-static" aria-hidden="true">
            <Coach
              tutorial={tutorial}
              done={noSteps}
              guide={false}
              cause={coachCause(level, catalog, t)}
            />
          </div>
        )}
        <p className="play-status" role={error ? "alert" : "status"}>
          {error}
        </p>
        <div className="play-dock">
          {trayParts.length > 0 && (
            <div className="dock-parts">
              <Tray
                parts={trayParts}
                api={noApi}
                disabled={!tutorial}
                attention={false}
                catalog={catalog}
                costs={Object.fromEntries(
                  trayParts.map((type) => [
                    type,
                    trayCost(type, level.spec, catalog, prices, tutorial?.trace),
                  ]),
                )}
              />
            </div>
          )}
          <button
            className={`btn ${tutorial ? "btn-text" : "btn-primary"} play-run`}
            type="button"
            aria-disabled="true"
          >
            {boardLevel && <Icon name="run" />}
            <span>{boardLevel ? t("play.run") : t("play.check")}</span>
          </button>
        </div>
      </div>
    </section>
  );
}
