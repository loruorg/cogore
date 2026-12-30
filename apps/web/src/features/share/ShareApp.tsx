import { BoardModel, boardView, createDocument, frameBounds, openLocalBoard } from "@cogore/board";
import { message } from "@cogore/i18n";
import type { BoardSnapshot, CorePack } from "@cogore/schema";
import { createSimulator, type SimulatorClient } from "@cogore/sim";
import { useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { type ApiTypes, api, result } from "../../lib/api";
import { boardRenderer } from "../../lib/features";
import { type Translate, useMessages } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";
import { createSavedBoard } from "../../state/boards";
import { loadPlayer, usePlayer } from "../../state/player";
import { AccountControl } from "../auth/AccountControl";
import { ReportButton, type ReportTarget } from "../moderation/ReportButton";
import { defaultSettings, sandboxLevel } from "../sandbox/settings";
import { ShareStars } from "./ShareStars";
import "./share.css";

type Runtime = {
  model: BoardModel;
  sim: SimulatorClient;
  fit: () => void;
  sandbox: boolean;
  par: CorePack["levels"][string]["par"] | null;
};
export default function ShareApp() {
  const [reportAccess, setReportAccess] = useState<{
    target: ReportTarget | null;
    checking: boolean;
  }>({ target: null, checking: true });
  return (
    <>
      <ShareContent reportAccess={setReportAccess} />
      <ReportButton {...reportAccess} />
    </>
  );
}
function ShareContent({
  reportAccess,
}: {
  reportAccess: (access: { target: ReportTarget | null; checking: boolean }) => void;
}) {
  const { t } = useMessages();
  // Async work reads the words here, so loading them does not restart it.
  const words = useRef<Translate>(t);
  words.current = t;
  const [share, setShare] = useState<ApiTypes["Share"] | null>(null),
    [error, setError] = useState("");
  const [runtime, setRuntime] = useState<Runtime | null>(null),
    [busy, setBusy] = useState(false),
    [notice, setNotice] = useState("");
  const host = useRef<HTMLDivElement>(null),
    player = usePlayer();
  const [embed, setEmbed] = useState(false);
  useEffect(() => {
    void loadPlayer();
    setEmbed(location.pathname.includes("/embed/"));
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: A changed account must recheck the server design gate.
  useEffect(() => {
    let cancelled = false;
    // Drop the prior account's full design before the access check can fail or wait.
    setShare(null);
    setRuntime(null);
    setNotice("");
    setError("");
    setBusy(false);
    reportAccess({ target: null, checking: true });
    const id = location.pathname.split("/").filter(Boolean).at(-1) || "";
    void api
      .GET("/v1/shares/{id}", { params: { path: { id } } })
      .then((value) => {
        const found = result(value);
        if (location.pathname.includes("/embed/") && !found.public)
          throw Error(words.current("share.page.noEmbed"));
        if (!cancelled) {
          setShare(found);
          reportAccess({
            target:
              found.payload.kind === "profile" && !location.pathname.includes("/embed/")
                ? { subjectKind: "profile", subjectId: found.payload.userId }
                : null,
            checking: false,
          });
          setError("");
          document.getElementById("share-initial")?.setAttribute("hidden", "");
        }
      })
      .catch(() => {
        if (!cancelled) {
          reportAccess({ target: null, checking: false });
          setError(words.current("share.page.unavailable"));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [player?.id]);
  const design =
    share?.payload.kind === "run" || share?.payload.kind === "daily" ? share.payload : null;
  const snapshot = design
    ? (design.snapshot ?? design.previewBoard)
    : share?.payload.kind === "board"
      ? share.payload.snapshot
      : null;
  useEffect(() => {
    if (!share || !snapshot || !host.current) return;
    let cancelled = false,
      dispose: (() => void) | undefined;
    setRuntime(null);
    void (async () => {
      const manifestResponse = await fetch("/packs/manifest.json");
      if (!manifestResponse.ok) throw Error(words.current("share.page.resources"));
      const manifest = (await manifestResponse.json()) as { core: { path: string } };
      const coreUrl = new URL(manifest.core.path, new URL("/packs/", location.origin));
      if (coreUrl.origin !== location.origin || !coreUrl.pathname.startsWith("/packs/"))
        throw Error(words.current("share.page.contentPath"));
      const response = await fetch(coreUrl);
      if (!response.ok) throw Error(words.current("share.page.resources"));
      const core = (await response.json()) as CorePack;
      if (share.contentVersion && share.contentVersion !== core.contentVersion)
        throw Error(words.current("share.page.oldContent"));
      if (cancelled || !host.current) return;
      const doc = createDocument(snapshot as BoardSnapshot);
      const model = new BoardModel(
        doc,
        new Map(Object.values(core.catalog.parts).map((part) => [part.id, part])),
      );
      model.editingEnabled.value = false;
      const view = boardView(host.current, model, boardRenderer),
        sim = createSimulator();
      const fit = () => {
        if (host.current)
          model.camera.value = frameBounds(
            model.scene.bounds(),
            host.current.clientWidth,
            host.current.clientHeight,
            32,
          );
      };
      const resize = new ResizeObserver(fit);
      resize.observe(host.current);
      fit();
      const built = design ? core.levels[design.levelRef] : undefined;
      const sandbox = !design;
      dispose = () => {
        resize.disconnect();
        sim.dispose();
        view.destroy();
        model.destroy();
        doc.destroy();
      };
      if (design && !built) throw Error(words.current("share.page.missingLevel"));
      const level = built?.spec ?? sandboxLevel(defaultSettings(model), snapshot as BoardSnapshot);
      view.trafficSource(sim, level.span);
      if (level.lab || !["build", "fix", "tune", "survive"].includes(level.type)) {
        setNotice(words.current("share.page.puzzle"));
        return;
      }
      const prices = core.prices[level.priceTable];
      if (!prices) throw Error(words.current("share.page.prices"));
      await sim.api.load(level, prices, snapshot.catalogVersion ?? core.catalog.version);
      await sim.api.setBoard(snapshot as BoardSnapshot);
      if (!cancelled) setRuntime({ model, sim, fit, sandbox, par: built?.par ?? null });
    })().catch((cause) => {
      dispose?.();
      dispose = undefined;
      if (!cancelled)
        setError(cause instanceof Error ? cause.message : words.current("share.page.boardFailed"));
    });
    return () => {
      cancelled = true;
      dispose?.();
    };
  }, [share, snapshot, design]);
  const run = async () => {
    if (!runtime || busy) return;
    setBusy(true);
    setError("");
    try {
      const checked = await runtime.sim.api.run({
        sandbox: runtime.sandbox,
        ...(runtime.par ? { par: runtime.par } : {}),
        visual: true,
        timeline: false,
      });
      setNotice(
        t("share.page.runResult", {
          what: design?.snapshot
            ? t("share.page.whatDesign")
            : design
              ? t("share.page.whatGiven")
              : t("share.page.whatBoard"),
          result: checked.report.pass ? t("share.page.passedWord") : t("share.page.failedWord"),
          p99: metricValue("p99", checked.report.p99Ms),
        }),
      );
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t("share.page.runFailed"));
    } finally {
      setBusy(false);
    }
  };
  const remix = async () => {
    if (!snapshot || (design && !design.snapshot)) return;
    setBusy(true);
    setError("");
    try {
      const saved = await createSavedBoard(
        t("share.page.remixTitle", { title: share?.title ?? t("share.page.whatBoard") }),
      );
      const local = await openLocalBoard(saved.storageId, snapshot as BoardSnapshot, {
        title: saved.title,
      });
      await local.save();
      await local.destroy();
      location.assign(`/sandbox#${saved.id}`);
    } catch {
      setError(t("share.page.remixFailed"));
      setBusy(false);
    }
  };
  if (!share)
    return error ? (
      <p role="alert" className="share-page share-message">
        {error}
      </p>
    ) : (
      <p role="status" className="share-page share-message">
        {t("share.page.opening")}
      </p>
    );
  const metrics = share.result;
  const profile = share.payload.kind === "profile" ? share.payload : null;
  const kind = profile
    ? message("profile.title")
    : design?.snapshot
      ? t("share.page.kindDesign")
      : design
        ? t("share.page.kindGiven")
        : t("share.page.kindBoard");
  const boardLabel = design?.snapshot
    ? t("share.page.boardDesign")
    : design
      ? t("share.page.boardGiven")
      : t("share.page.boardShared");
  return (
    <section
      className={`share-page${embed ? " share-embed" : ""}`}
      aria-label={t("share.page.label")}
    >
      <header className="share-head">
        <div>
          <h1>{share.title}</h1>
          <p className="share-kind">{kind}</p>
        </div>
        {!embed && <AccountControl />}
      </header>
      {profile && (
        <>
          <a
            className="btn btn-primary share-main"
            href={`/u/${encodeURIComponent(profile.handle)}`}
          >
            {message("profile.title")} · {profile.handle}
          </a>
          {share.ogUrl && (
            <img
              className="share-card"
              src={share.ogUrl}
              alt={message("profile.card")}
              width={1200}
              height={630}
            />
          )}
        </>
      )}
      {design && !embed && (
        <a className="btn btn-primary share-main" href={`/play/${design.levelRef}`}>
          {t("share.page.play")}
          <Icon name="forward" />
        </a>
      )}
      {metrics && (
        <dl className="share-metrics">
          <div data-pass={metrics.pass}>
            <dt>{t("share.page.result")}</dt>
            <dd>
              <Icon name={metrics.pass ? "pass" : "fail"} />
              {metrics.pass ? t("share.page.passed") : t("share.page.failed")}
            </dd>
          </div>
          <div>
            <dt>{t("share.page.stars")}</dt>
            <dd>
              <ShareStars count={metrics.stars} />
              <span className="share-stars-text">
                {t("share.page.starsValue", { count: metrics.stars })}
              </span>
            </dd>
          </div>
          <div>
            <dt>{t("share.page.cost")}</dt>
            <dd>{metricValue("cost", metrics.costUsdMonth)}</dd>
          </div>
          <div>
            <dt>{t("share.page.p99")}</dt>
            <dd>{metricValue("p99", metrics.p99Ms)}</dd>
          </div>
        </dl>
      )}
      {error && share.ogUrl && (
        <img
          className="share-card"
          src={share.ogUrl}
          alt={t("share.page.cardAlt", { title: share.title })}
          width={1200}
          height={630}
        />
      )}
      {design && !design.snapshot && (
        <p className="share-gate">
          {design.designAccess === "daily_open"
            ? t("share.page.gateDaily")
            : t("share.page.gateLevel")}
        </p>
      )}
      <div className="share-stage" data-board={snapshot ? "true" : undefined}>
        {snapshot && <div ref={host} className="share-board" role="img" aria-label={boardLabel} />}
        <div className="share-actions">
          {runtime && (
            <button
              className={embed ? "btn btn-primary share-main" : "btn btn-text"}
              type="button"
              disabled={busy}
              onClick={() => void run()}
            >
              <Icon name="run" />
              {busy
                ? t("share.page.running")
                : design?.snapshot
                  ? t("share.page.runDesign")
                  : design
                    ? t("share.page.runGiven")
                    : t("share.page.runBoard")}
            </button>
          )}
          {runtime && (
            <button className="btn btn-text" type="button" onClick={runtime.fit}>
              <Icon name="fit" />
              {t("share.page.fit")}
            </button>
          )}
          {snapshot && (!design || design.snapshot) && !embed && (
            <button
              className="btn btn-text"
              type="button"
              disabled={busy}
              onClick={() => void remix()}
            >
              {t("share.page.remix")}
            </button>
          )}
          {embed && (
            <a className="btn btn-text" href={share.url} target="_blank" rel="noopener">
              {t("share.page.openInCogore")}
              <Icon name="share" />
            </a>
          )}
        </div>
      </div>
      {error && (
        <p role="alert" className="share-error">
          {error}
        </p>
      )}
      <p role="status" className="share-note">
        {notice}
      </p>
    </section>
  );
}
