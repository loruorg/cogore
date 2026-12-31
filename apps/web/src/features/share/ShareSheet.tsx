import { localeFromPath, localeTags, message } from "@cogore/i18n";
import { checkedPreview, formatShareText, type ShareTextMessages } from "@cogore/share";
import { useEffect, useRef, useState } from "react";
import { ApiError, type ApiTypes, api, apiOrigin, mutation, result } from "../../lib/api";
import { copyText } from "../../lib/clipboard";
import { dailyDate } from "../../lib/daily-number";
import { feedback } from "../../lib/feedback";
import { useMessages } from "../../lib/i18n";
import { usePlayer } from "../../state/player";
import { Turnstile } from "../auth/Turnstile";
import "../../styles/sheet.css";
import { Icon } from "../../components/Icon";
import { metricValue } from "../../lib/metrics";
import { ShareStars } from "./ShareStars";
import "./share.css";

export type ShareDraft = Extract<
  ApiTypes["ShareCreate"],
  { kind: "run" | "daily" | "board" | "profile" }
>;
const catalogs = import.meta.glob<{ default: ShareTextMessages }>(
  "../../../../../packages/i18n/messages/*.json",
);
async function textFor(share: ApiTypes["Share"]) {
  if (!share.result || (share.payload.kind !== "run" && share.payload.kind !== "daily"))
    return `${share.title}\n${share.url}`;
  const locale = localeFromPath(location.pathname);
  const load = catalogs[`../../../../../packages/i18n/messages/${locale}.json`];
  if (!load) throw Error("Share text is unavailable for this language.");
  const words = (await load()).default;
  const numbers = {
    locale: localeTags[locale],
    title: share.title,
    pass: share.result.pass,
    stars: Math.max(0, Math.min(3, share.result.stars)) as 0 | 1 | 2 | 3,
    p99Ms: share.result.p99Ms,
    costUsdMonth: share.result.costUsdMonth,
    parts: share.result.parts,
    url: share.url,
  };
  return formatShareText(
    share.payload.kind === "daily"
      ? { ...numbers, kind: "daily", dailyDate: dailyDate(share.payload.dailyNumber) }
      : { ...numbers, kind: "level" },
    words,
  );
}

export default function ShareSheet({
  draft,
  title,
  close,
}: {
  draft: ShareDraft;
  title: string;
  close: () => void;
}) {
  const { t } = useMessages();
  const player = usePlayer();
  const [online, setOnline] = useState(true);
  useEffect(() => {
    const update = () => setOnline(navigator.onLine);
    update();
    window.addEventListener("online", update);
    window.addEventListener("offline", update);
    return () => {
      window.removeEventListener("online", update);
      window.removeEventListener("offline", update);
    };
  }, []);
  const dialog = useRef<HTMLDialogElement>(null);
  const ready = useRef<HTMLDivElement>(null);

  const [publicShare, setPublicShare] = useState(false),
    [label, setLabel] = useState(title);
  const [proof, setProof] = useState(""),
    [proofVersion, setProofVersion] = useState(0);
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [notice, setNotice] = useState("");
  const [share, setShare] = useState<ApiTypes["Share"] | null>(null),
    [text, setText] = useState("");
  const [file, setFile] = useState<File | null>(null);
  const [preview, setPreview] = useState("");
  useEffect(() => {
    const active = document.activeElement;
    dialog.current?.showModal();
    return () => {
      dialog.current?.close();
      if (active instanceof HTMLElement) active.focus();
    };
  }, []);
  const prepare = async () => {
    if (busy || (!player && !proof)) return;
    setBusy(true);
    setError("");
    try {
      const checked = result(
        await api.POST("/v1/shares", {
          ...mutation,
          body: {
            ...draft,
            ...(draft.kind === "profile" ? {} : { title: label }),
            public: publicShare,
            locale: localeFromPath(location.pathname),
            theme: document.documentElement.dataset.theme || "oxblood",
            turnstile: player ? null : proof,
          },
        }),
      );
      setShare(checked);
      setText(await textFor(checked));
      try {
        const svg = await fetch(
          `${apiOrigin}/v1/shares/${checked.id}/preview.svg?image=${encodeURIComponent(checked.ogUrl ?? "")}`,
          {
            credentials: "omit",
            signal: AbortSignal.timeout(5000),
          },
        );
        if (svg.ok) setPreview(checkedPreview(await svg.text()));
      } catch {
        /* The PNG remains a safe preview when the outlined SVG is unavailable. */
      }
      if (checked.ogUrl) {
        try {
          const response = await fetch(checked.ogUrl, {
            credentials: "omit",
            signal: AbortSignal.timeout(8_000),
          });
          if (response.ok && response.headers.get("content-type")?.startsWith("image/png")) {
            const blob = await response.blob();
            if (blob.size <= 8_000_000)
              setFile(new File([blob], "cogore-result.png", { type: "image/png" }));
          }
        } catch {
          /* A link and text remain usable when image download fails. */
        }
      }
    } catch (cause) {
      setError(
        cause instanceof ApiError && cause.status === 503
          ? t("share.sheet.imageWait")
          : cause instanceof Error
            ? cause.message
            : t("share.sheet.failed"),
      );
    } finally {
      setBusy(false);
      setProof("");
      setProofVersion((value) => value + 1);
    }
  };
  const send = async () => {
    if (!share) return;
    setError("");
    setNotice("");
    const data = { title: share.title, text, url: share.url };
    try {
      if (navigator.share) {
        if (file && navigator.canShare?.({ files: [file] })) {
          try {
            await navigator.share({ ...data, files: [file] });
          } catch (cause) {
            if (cause instanceof DOMException && cause.name === "AbortError") return;
            await navigator.share(data);
          }
        } else await navigator.share(data);
        feedback("copy");
        setNotice(t("share.sheet.shared"));
      } else {
        await copyText(text);
        setNotice(t("share.sheet.textCopied"));
      }
    } catch (cause) {
      if (!(cause instanceof DOMException && cause.name === "AbortError"))
        setError(t("share.sheet.menuUnavailable"));
    }
  };
  const saveImage = () => {
    if (!file) return;
    const url = URL.createObjectURL(file),
      anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = file.name;
    document.body.append(anchor);
    anchor.click();
    anchor.remove();
    setTimeout(() => URL.revokeObjectURL(url), 60_000);
    setNotice(t("share.sheet.downloadStarted"));
  };
  const copy = async (value: string) => {
    try {
      await copyText(value);
      setNotice(t("share.sheet.linkCopied"));
      setError("");
    } catch {
      setError(t("share.sheet.copyUnavailable"));
    }
  };
  const cardLabel =
    draft.kind === "profile"
      ? message("profile.card")
      : draft.kind === "board"
        ? t("share.sheet.cardBoard")
        : t("share.sheet.cardResult");
  // The prepare button goes away when the share is ready, so focus moves into the result.
  useEffect(() => {
    if (share) ready.current?.querySelector<HTMLElement>("input, button")?.focus();
  }, [share]);
  return (
    <dialog
      ref={dialog}
      className="sheet share-sheet"
      aria-labelledby="share-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) close();
      }}
    >
      <div className="sheet-grab" aria-hidden="true">
        <svg viewBox="0 0 40 6" focusable="false" aria-hidden="true">
          <path d="M3 3H37" />
        </svg>
      </div>
      <header className="sheet-head">
        <h2 id="share-title" className="sheet-title">
          {t("share.sheet.title")}
        </h2>
        <button type="button" className="btn btn-text sheet-close" disabled={busy} onClick={close}>
          {t("share.sheet.close")}
        </button>
      </header>
      {!share ? (
        <form
          className="share-form"
          onSubmit={(event) => {
            event.preventDefault();
            void prepare();
          }}
        >
          <p>
            {draft.kind === "profile"
              ? message("profile.shareHelp")
              : draft.kind === "board"
                ? t("share.sheet.helpBoard")
                : t("share.sheet.helpResult")}
          </p>
          {draft.kind !== "profile" && (
            <label>
              {t("share.sheet.titleField")}
              <input
                value={label}
                autoComplete="off"
                enterKeyHint="go"
                maxLength={60}
                onChange={(event) => setLabel(event.target.value)}
              />
            </label>
          )}
          <label className="share-check">
            <input
              type="checkbox"
              role="switch"
              aria-checked={publicShare}
              checked={publicShare}
              onChange={(event) => setPublicShare(event.target.checked)}
            />
            <span>{t("share.sheet.public")}</span>
          </label>
          <p className="share-note">
            {publicShare ? t("share.sheet.publicNote") : t("share.sheet.unlistedNote")}
          </p>
          {!player && <Turnstile onToken={setProof} version={proofVersion} />}
          <button
            className="btn btn-primary share-main"
            type="submit"
            disabled={busy || !online || (!player && !proof)}
          >
            {busy
              ? t("share.sheet.preparing")
              : error
                ? t("share.sheet.retry")
                : t("share.sheet.prepare")}
          </button>
        </form>
      ) : (
        <div className="share-ready" ref={ready}>
          {preview ? (
            <div
              className="share-card"
              role="img"
              aria-label={`${share.title}: ${cardLabel}`}
              // biome-ignore lint/security/noDangerouslySetInnerHtml: checkedPreview permits only safe generated drawing elements and local clip paths.
              dangerouslySetInnerHTML={{ __html: preview }}
            />
          ) : share.ogUrl ? (
            <img
              className="share-card"
              src={share.ogUrl}
              alt={`${share.title}: ${cardLabel}`}
              width={1200}
              height={630}
            />
          ) : (
            share.result && (
              // No card image yet: the same facts as one plain summary.
              <div className="share-summary">
                <p className="share-summary-title">{share.title}</p>
                <p className="share-summary-result" data-pass={share.result.pass}>
                  <Icon name={share.result.pass ? "pass" : "fail"} />
                  {share.result.pass ? t("share.page.passed") : t("share.page.failed")}
                  <ShareStars count={share.result.stars} />
                </p>
                <dl className="share-summary-numbers">
                  <div>
                    <dt>{t("share.page.p99")}</dt>
                    <dd className="tabular">{metricValue("p99", share.result.p99Ms)}</dd>
                  </div>
                  <div>
                    <dt>{t("share.page.cost")}</dt>
                    <dd className="tabular">{metricValue("cost", share.result.costUsdMonth)}</dd>
                  </div>
                </dl>
              </div>
            )
          )}
          {share.titleStatus !== "approved" && (
            <p className="share-note">{t("share.sheet.checkedTitle")}</p>
          )}
          <button type="button" className="btn btn-primary share-main" onClick={() => void send()}>
            {typeof navigator.share !== "function"
              ? t("share.sheet.copyText")
              : file && navigator.canShare?.({ files: [file] })
                ? draft.kind === "board" || draft.kind === "profile"
                  ? t("share.sheet.shareImageLink")
                  : t("share.sheet.shareImageResult")
                : t("share.sheet.shareTextLink")}
          </button>
          <div className="share-actions">
            <button type="button" className="btn btn-text" onClick={() => void copy(share.url)}>
              {t("share.sheet.copyLink")}
            </button>
            <button type="button" className="btn btn-text" disabled={!file} onClick={saveImage}>
              {t("share.sheet.saveImage")}
            </button>
            <a className="btn btn-text" href={share.url}>
              {t("share.sheet.open")}
            </a>
          </div>
          <label>
            {t("share.sheet.text")}
            <textarea rows={4} readOnly value={text} onFocus={(event) => event.target.select()} />
          </label>
          <label>
            {t("share.sheet.link")}
            <input readOnly value={share.url} onFocus={(event) => event.target.select()} />
          </label>
        </div>
      )}
      {!online && (
        <p role="status" className="share-note">
          {t("share.sheet.offline")}
        </p>
      )}
      {error && (
        <p role="alert" className="share-error">
          {error}
        </p>
      )}
      <p role="status" className="share-note">
        {notice}
      </p>
    </dialog>
  );
}
