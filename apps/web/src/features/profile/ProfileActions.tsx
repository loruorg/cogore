import { formatNumber } from "@cogore/i18n";
import { useEffect, useState } from "react";
import { type ApiTypes, api, result } from "../../lib/api";
import { type Locale, useMessages } from "../../lib/i18n";
import { usePlayer } from "../../state/player";
import { AccountControl } from "../auth/AccountControl";
import { FriendRequestButton } from "../friends/FriendRequestButton";
import { motionReduced } from "../map/useCountUp";
import { ReportButton } from "../moderation/ReportButton";
import ShareSheet from "../share/ShareSheet";
import { ProfileRivals } from "./ProfileRivals";
import "./profile.css";

type Identity = {
  id: string;
  handle: string;
  words: { share: string; unavailable: string; retry: string; checking: string };
};
function initial(): Identity | null {
  try {
    const value: unknown = JSON.parse(
      document.getElementById("cogore-profile")?.textContent ?? "null",
    );
    if (
      !value ||
      typeof value !== "object" ||
      !("id" in value) ||
      !("handle" in value) ||
      !("words" in value)
    )
      return null;
    if (
      typeof value.id !== "string" ||
      typeof value.handle !== "string" ||
      !value.words ||
      typeof value.words !== "object"
    )
      return null;
    for (const key of ["share", "unavailable", "retry", "checking"]) {
      if (typeof Reflect.get(value.words, key) !== "string") return null;
    }
    return value as Identity;
  } catch {
    return null;
  }
}
/**
 * RET-11: the public HTML shows mastery states only. The owner's own view adds the
 * percentages from `/v1/me/progression` into the empty slot of each concept.
 */
function showPercents(concepts: ApiTypes["ConceptMastery"][] | null, locale: Locale) {
  const values = new Map(concepts?.map((item) => [item.conceptId, item.mastery]) ?? []);
  for (const slot of document.querySelectorAll<HTMLElement>("#profile-initial [data-concept]")) {
    const target = slot.querySelector<HTMLElement>("[data-percent]");
    const value = values.get(slot.dataset.concept ?? "");
    if (!target) continue;
    target.textContent =
      value === undefined
        ? ""
        : ` · ${formatNumber(Math.max(0, Math.min(1, value)) * 100, locale, { maximumFractionDigits: 0 })}%`;
  }
}

/**
 * The stats of the server HTML count up from 0 once, when they are first on screen
 *. The server text is the end state, so a page with no script or with reduced
 * motion shows the numbers at once.
 */
function countUpStats() {
  if (motionReduced()) return () => {};
  const cells = [...document.querySelectorAll<HTMLElement>("#profile-initial .profile-stats dd")];
  const frames = new Set<number>();
  const run = (cell: HTMLElement) => {
    const text = cell.textContent ?? "";
    if (!/^\d{1,9}$/.test(text)) return;
    const target = Number(text);
    const start = performance.now();
    const step = (now: number) => {
      const t = Math.min(1, (now - start) / 600);
      cell.textContent = String(Math.round(target * (1 - (1 - t) ** 3)));
      if (t < 1) frames.add(requestAnimationFrame(step));
      else cell.textContent = text;
    };
    frames.add(requestAnimationFrame(step));
  };
  const seen = new IntersectionObserver((entries) => {
    for (const entry of entries)
      if (entry.isIntersecting) {
        seen.unobserve(entry.target);
        run(entry.target as HTMLElement);
      }
  });
  for (const cell of cells) seen.observe(cell);
  return () => {
    seen.disconnect();
    for (const frame of frames) cancelAnimationFrame(frame);
  };
}

/** The static body remains the full JS-off page. This owner only adds actions. */
export default function ProfileActions() {
  const { t, locale } = useMessages();
  const player = usePlayer();
  const [own, setOwn] = useState(false);
  const [identity, setIdentity] = useState<Identity | null>(null);
  const [profile, setProfile] = useState<ApiTypes["PublicProfile"] | null>(null);
  const [checking, setChecking] = useState(true),
    [failed, setFailed] = useState(false);
  const [retry, setRetry] = useState(0),
    [sharing, setSharing] = useState(false);
  useEffect(() => {
    setIdentity(initial());
    return countUpStats();
  }, []);
  // A changed account must recheck access before it can use an action.
  // biome-ignore lint/correctness/useExhaustiveDependencies: Account changes and explicit retries require a fresh access check.
  useEffect(() => {
    if (!identity) return;
    const abort = new AbortController();
    const body = document.getElementById("profile-initial");
    setProfile(null);
    setChecking(true);
    setFailed(false);
    setSharing(false);
    let generation = 0;
    const check = () => {
      const current = ++generation;
      setChecking(true);
      setProfile(null);
      setSharing(false);
      void api
        .GET("/v1/profiles/{handle}", {
          params: { path: { handle: identity.handle } },
          signal: abort.signal,
          cache: "no-store",
        })
        .then((response) => {
          const found = result(response);
          if (found.id !== identity.id || found.handle !== identity.handle)
            throw Error("Profile changed");
          if (!abort.signal.aborted && generation === current) {
            setProfile(found);
            setFailed(false);
            setChecking(false);
            if (body) body.hidden = false;
          }
        })
        .catch(() => {
          if (!abort.signal.aborted && generation === current) {
            setProfile(null);
            setFailed(true);
            setChecking(false);
            setSharing(false);
            if (body) body.hidden = true;
          }
        });
    };
    check();
    const visible = () => {
      if (document.visibilityState === "visible") check();
    };
    window.addEventListener("online", check);
    document.addEventListener("visibilitychange", visible);
    return () => {
      abort.abort();
      window.removeEventListener("online", check);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [identity, player?.id, retry]);
  // The private view: only the signed-in owner gets the numbers.
  useEffect(() => {
    const mine = Boolean(profile && player?.id === profile.id);
    setOwn(false);
    showPercents(null, locale);
    if (!mine) return;
    let cancelled = false;
    void api
      .GET("/v1/me/progression", { cache: "no-store" })
      .then(result)
      .then((found) => {
        if (cancelled) return;
        showPercents(found.concepts, locale);
        setOwn(true);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [profile, player?.id, locale]);
  if (!identity) return null;
  const owner = Boolean(profile && player && player.id === profile.id);
  return (
    <>
      <div className="profile-actions">
        {own && <p className="profile-private">{t("progress.privateNote")}</p>}
        <AccountControl />
        {checking && <p role="status">{identity.words.checking}</p>}
        {failed && (
          <div role="alert">
            <p>{identity.words.unavailable}</p>
            <button
              type="button"
              className="btn btn-secondary"
              onClick={() => setRetry((value) => value + 1)}
            >
              {identity.words.retry}
            </button>
          </div>
        )}
        {profile && player?.id === profile.id && (
          <button
            className="btn btn-primary profile-share"
            type="button"
            disabled={checking}
            onClick={() => setSharing(true)}
          >
            {identity.words.share}
          </button>
        )}
        <FriendRequestButton
          target={profile ? { id: profile.id, handle: profile.handle } : null}
          checking={checking}
        />
        <ReportButton
          target={profile ? { subjectKind: "profile", subjectId: profile.id } : null}
          checking={checking}
        />
        {sharing && profile && player?.id === profile.id && (
          <ShareSheet
            draft={{ kind: "profile", userId: profile.id }}
            title={profile.handle}
            close={() => setSharing(false)}
          />
        )}
      </div>
      {owner && player && <ProfileRivals key={`rivals-${player.id}`} userId={player.id} />}
    </>
  );
}
