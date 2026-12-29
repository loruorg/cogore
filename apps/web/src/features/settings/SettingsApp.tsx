import { formatNumber, type Locale, localeTags } from "@cogore/i18n";
import { houseThemes, type Theme } from "@cogore/ui";
import {
  type CSSProperties,
  type ReactNode,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { Icon } from "../../components/Icon";
import { type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { applyAppearance } from "../../lib/appearance";
import { accountsEnabled } from "../../lib/features";
import { useMessages } from "../../lib/i18n";
import { dateText, withNodes } from "../../lib/i18n-rich";
import { quietOn, setQuiet } from "../../lib/quiet";
import { setSoundOn, soundOn } from "../../lib/sound";
import {
  defaultPreferences,
  localDB,
  readSettings,
  type Settings,
  writeSettings,
} from "../../state/local";
import { loadPlayer, setPlayer, signOut, usePlayer, useSignInCompletion } from "../../state/player";
import { listenForCompletion } from "../../state/signin-completion";
import { AccountControl } from "../auth/AccountControl";
import { RecoveryCancel } from "../auth/RecoveryApp";
import { DiscordSettings } from "../connect/discord";
import { TelegramSettings } from "../connect/telegram";
import { FriendsSettings } from "../friends/FriendsSettings";
import { useFriendWords } from "../friends/words";
import { InstallAction, UpdateAction } from "../pwa/PwaActions";
import { CountrySettings } from "./CountrySettings";
import { KeyboardSettings } from "./KeyboardSettings";
import { LanguageSettings } from "./LanguageSettings";
import type { NoticeLevels } from "./NoticeInbox";
import { NotificationSettings } from "./NotificationSettings";
import { PrivacySettings } from "./PrivacySettings";
import { ProfileSettings } from "./ProfileSettings";
import { usePrivacyWords } from "./privacy-words";
import { SecuritySettings } from "./SecuritySettings";
import { SwitchRow } from "./SwitchRow";
import { WeeklyGoalSettings } from "./WeeklyGoalSettings";
import "./settings.css";

const OPEN_ALL = "cogore:open-all";

/** A small static board in one theme's colors: parts with light lines on a dark board by
 * Night, dark lines on white parts by Day, idle traces in gray and the busy path in ink
 * with a few requests on it. */
function BoardPicture({ theme }: { theme: Theme }) {
  const colors = theme.colors;
  const parts = [
    [26, 43],
    [75, 23],
    [111, 23],
    [111, 63],
    [174, 43],
  ];
  return (
    <>
      <path fill={colors.mask} d="M0 0h200v86H0z" />
      <path
        d="M75 23V63H111M111 63L132 43M111 23L132 43"
        stroke={colors.copper}
        strokeWidth="1.5"
        strokeLinecap="round"
        strokeLinejoin="round"
        fill="none"
      />
      <path
        d="M26 43H55L75 23H111M132 43H174"
        stroke={colors["copper-hot"]}
        strokeWidth="1.75"
        strokeLinecap="round"
        strokeLinejoin="round"
        fill="none"
      />
      {[
        [44, 43],
        [93, 23],
        [153, 43],
      ].map(([x, y]) => (
        <circle key={`${x}:${y}`} cx={x} cy={y} r="2" fill={colors.signal} />
      ))}
      {parts.map(([x = 0, y = 0]) => (
        <g key={`${x}:${y}`}>
          <rect
            x={x - 10}
            y={y - 10}
            width="20"
            height="20"
            rx="4"
            fill={colors.chip}
            stroke={colors.pad}
            strokeWidth="1.25"
          />
          <rect
            x={x - 4}
            y={y - 4}
            width="8"
            height="8"
            rx="1.5"
            fill="none"
            stroke={colors.copper}
            strokeWidth="1"
          />
        </g>
      ))}
    </>
  );
}
function Preview({ themes }: { themes: Theme[] }) {
  const clip = useId();
  const [first, second] = themes;
  return (
    <svg viewBox="0 0 200 86" aria-hidden="true" focusable="false">
      {first && <BoardPicture theme={first} />}
      {second && (
        <>
          <clipPath id={clip}>
            <path d="M143 0H200V86H57Z" />
          </clipPath>
          <g clipPath={`url(#${clip})`}>
            <BoardPicture theme={second} />
          </g>
        </>
      )}
    </svg>
  );
}

function ThemeCard({
  id,
  name,
  note,
  themes,
  selected,
  selectedLabel,
  choose,
}: {
  id: string;
  name: string;
  note: string;
  themes: Theme[];
  selected: boolean;
  selectedLabel: string;
  choose: () => void;
}) {
  // A card for one theme is drawn in that theme. The device card keeps the page theme.
  const own = themes.length === 1 ? themes[0] : undefined;
  const paint = own
    ? ({
        "--tc-bg": own.colors["mask-raised"],
        "--tc-ink": own.colors.silk,
        "--tc-muted": own.colors["silk-muted"],
      } as CSSProperties)
    : undefined;
  return (
    <button
      type="button"
      className="theme-card"
      style={paint}
      aria-pressed={selected}
      aria-labelledby={`${id}-name`}
      aria-describedby={`${id}-note`}
      onClick={choose}
    >
      <Preview themes={themes} />
      <span className="theme-card-text">
        <span className="theme-card-name" id={`${id}-name`}>
          {name}
        </span>
        <span className="theme-card-note" id={`${id}-note`}>
          {note}
        </span>
        <span className="theme-card-mark" aria-hidden="true">
          <Icon name="pass" />
        </span>
        {selected && <span className="sr-only">{selectedLabel}</span>}
      </span>
    </button>
  );
}

function SelectRow({
  label,
  help,
  children,
}: {
  label: string;
  help?: string;
  children: (ids: { name: string; help?: string }) => ReactNode;
}) {
  const id = useId();
  return (
    <div className="setting-row setting-row-select">
      <span className="setting-text">
        <label className="setting-name" htmlFor={`${id}-control`} id={`${id}-name`}>
          {label}
        </label>
        {help && (
          <span className="setting-help" id={`${id}-help`}>
            {help}
          </span>
        )}
      </span>
      {children({ name: `${id}-control`, ...(help ? { help: `${id}-help` } : {}) })}
    </div>
  );
}

function readOpenAll() {
  try {
    return localStorage.getItem(OPEN_ALL) === "1";
  } catch {
    return false;
  }
}

export default function SettingsApp({
  noticeLevels,
  languages = ["en"],
}: {
  noticeLevels: NoticeLevels;
  /** Published site locales (the page passes `publishedLocales()`). English only today. */
  languages?: readonly Locale[];
}) {
  const friendWords = useFriendWords();
  const privacyWords = usePrivacyWords();
  const { locale, t } = useMessages();
  const signInTrigger = useRef<HTMLButtonElement>(null);
  const focusSignIn = useCallback(() => {
    // After a sign-in the trigger is gone; focus stays in the account section.
    (signInTrigger.current ?? document.getElementById("account-title"))?.focus();
    void readSettings().then((value) => {
      latest.current = value;
      setSettings(value);
    });
  }, []);
  const user = usePlayer(),
    [signin, setSignin] = useState(0);
  const completionHeld = useSignInCompletion();
  // Sound and quiet mode belong to this device, not to the account.
  const [device, setDevice] = useState({ sound: true, quiet: false });
  useEffect(() => setDevice({ sound: soundOn(), quiet: quietOn() }), []);
  const [settings, setSettings] = useState<Settings>({
    prefs: defaultPreferences,
    locale: "en",
    updatedAt: "",
  });
  // Quick changes in a row must each build on the last saved choice.
  const latest = useRef(settings);
  const [ready, setReady] = useState(false),
    [status, setStatus] = useState(""),
    [error, setError] = useState("");
  const [openAll, setOpenAll] = useState(false);
  const [stored, setStored] = useState<{ passed: number; boards: number } | null>(null);
  useEffect(() => {
    const refresh = () => void loadPlayer();
    refresh();
    setOpenAll(readOpenAll());
    void readSettings()
      .then((value) => {
        latest.current = value;
        setSettings(value);
        setReady(true);
      })
      .catch((error) => setError(errorText(error)));
    void localDB()
      .then(async (db) => {
        const [progress, boards] = await Promise.all([db.getAll("progress"), db.count("boards")]);
        setStored({ passed: progress.filter((entry) => entry.firstPassAt).length, boards });
      })
      .catch(() => {});
    return listenForCompletion(refresh);
  }, []);
  useEffect(() => {
    if (!status) return;
    const timer = setTimeout(() => setStatus(""), 4000);
    return () => clearTimeout(timer);
  }, [status]);
  async function save(change: Partial<ApiTypes["Preferences"]>): Promise<boolean> {
    setError("");
    setStatus("");
    const prefs = { ...latest.current.prefs, ...change };
    const value = { ...latest.current, prefs, updatedAt: new Date().toISOString() };
    latest.current = value;
    setSettings(value);
    applyAppearance(value);
    try {
      await writeSettings(value);
      if (accountsEnabled && user) {
        const { dailyReminder: _dailyReminder, timezone: _timezone, ...appearance } = prefs;
        setPlayer(result(await api.PATCH("/v1/me", { ...mutation, body: { prefs: appearance } })));
        setStatus(t("settings.saved.synced"));
      } else setStatus(t("settings.saved.device"));
      return true;
    } catch (error) {
      setError(errorText(error));
      return false;
    }
  }
  /** The site language: on this device, and in the profile for a signed-in player. */
  async function chooseLanguage(locale: Locale) {
    const value = { ...latest.current, locale, updatedAt: new Date().toISOString() };
    latest.current = value;
    await writeSettings(value);
    if (accountsEnabled && user)
      setPlayer(result(await api.PATCH("/v1/me", { ...mutation, body: { locale } })));
    setStatus(t("settings.language.saved"));
  }
  const prefs = settings.prefs;
  const signedIn = accountsEnabled && !!user;
  const themeChoice = prefs.followOsTheme ? "device" : prefs.theme;
  const [dark, light] = houseThemes;
  const counted = (key: "settings.stored.passed" | "settings.stored.boards", count: number) =>
    t(`${key}.${new Intl.PluralRules(localeTags[locale]).select(count)}`, {
      count: formatNumber(count, locale),
    });
  return (
    <div className="settings">
      <nav className="settings-nav" aria-label={t("settings.sections")}>
        <ul>
          {accountsEnabled && (
            <li>
              <a href="#account">{t("nav.account")}</a>
            </li>
          )}
          <li>
            <a href="#appearance">{t("settings.appearance.title")}</a>
          </li>
          <li>
            <a href="#language">{t("settings.language")}</a>
          </li>
          <li>
            <a href="#keyboard">{t("settings.keyboard.title")}</a>
          </li>
          <li>
            <a href="#levels">{t("play.levels")}</a>
          </li>
          {signedIn && (
            <>
              <li>
                <a href="#security">{t("settings.security.title")}</a>
              </li>
              <li>
                <a href="#notifications">{t("settings.notifications.title")}</a>
              </li>
              <li>
                <a href="#weekly-goal">{t("weeklyGoal.title")}</a>
              </li>
              <li>
                <a href="#privacy">{privacyWords("settings.privacy.title")}</a>
              </li>
              <li>
                <a href="#friends">{friendWords("friends.title")}</a>
              </li>
            </>
          )}
          <li>
            <a href="#discord">{t("discord.title")}</a>
          </li>
          <li>
            <a href="#telegram">{t("telegram.title")}</a>
          </li>
          <li>
            <a href={signedIn ? "#device" : "#data"}>
              {signedIn ? t("settings.device.title") : t("settings.data.title")}
            </a>
          </li>
        </ul>
      </nav>
      <div className="settings-content">
        {error && (
          <p className="settings-error" role="alert">
            {error}
          </p>
        )}
        <UpdateAction />
        {accountsEnabled && <RecoveryCancel />}
        {accountsEnabled && (
          <section id="account" className="settings-section" aria-labelledby="account-title">
            <h2 id="account-title" tabIndex={-1}>
              {t("nav.account")}
            </h2>
            {user ? (
              <>
                <p>
                  {withNodes(t("settings.account.signedIn"), {
                    handle: <strong>{user.handle}</strong>,
                  })}
                </p>
                <p className="setting-help">{user.email || t("settings.account.passkey")}</p>
                <ProfileSettings key={`profile-${user.id}`} user={user} />
                <CountrySettings key={user.id} user={user} />
                {user.deletionScheduledAt && (
                  <p role="alert">
                    {t("settings.account.deletion", {
                      date: dateText(user.deletionScheduledAt, locale),
                    })}
                  </p>
                )}
                <button
                  className="btn btn-text"
                  type="button"
                  onClick={() => {
                    void signOut().catch((error) => setError(errorText(error)));
                  }}
                >
                  {t("auth.signOut")}
                </button>
              </>
            ) : (
              <>
                <p>{t("settings.account.signInLead")}</p>
                <button
                  ref={signInTrigger}
                  className="btn btn-primary"
                  type="button"
                  disabled={!ready}
                  onClick={() => {
                    if (completionHeld) location.assign("/signin/link#complete");
                    else setSignin((value) => value + 1);
                  }}
                >
                  {completionHeld ? t("auth.finishSignIn") : t("auth.signIn")}
                </button>
              </>
            )}
          </section>
        )}
        <section id="appearance" className="settings-section" aria-labelledby="appearance-title">
          <h2 id="appearance-title">{t("settings.appearance.title")}</h2>
          <fieldset className="settings-fields" disabled={!ready}>
            <fieldset className="theme-picker">
              <legend className="setting-name">{t("settings.theme")}</legend>
              <div className="theme-cards">
                {dark && light && (
                  <ThemeCard
                    id="theme-device"
                    name={t("settings.theme.device")}
                    note={t("settings.theme.deviceNote")}
                    themes={[dark, light]}
                    selected={themeChoice === "device"}
                    selectedLabel={t("settings.theme.selected")}
                    choose={() => void save({ followOsTheme: true })}
                  />
                )}
                {houseThemes.map((theme) => (
                  <ThemeCard
                    key={theme.id}
                    id={`theme-${theme.id}`}
                    name={theme.name}
                    note={
                      theme.appearance === "dark"
                        ? t("settings.theme.dark")
                        : t("settings.theme.light")
                    }
                    themes={[theme]}
                    selected={themeChoice === theme.id}
                    selectedLabel={t("settings.theme.selected")}
                    choose={() => void save({ theme: theme.id, followOsTheme: false })}
                  />
                ))}
              </div>
            </fieldset>
            <SwitchRow
              label={t("settings.motion.label")}
              help={t("settings.motion.help")}
              checked={prefs.reducedMotion}
              onChange={(reducedMotion) => void save({ reducedMotion })}
            />
            <SwitchRow
              label={t("settings.sound.label")}
              help={t("settings.sound.help")}
              checked={device.sound}
              onChange={(on) => {
                setSoundOn(on);
                setDevice((now) => ({ ...now, sound: on }));
              }}
            />
            <SwitchRow
              label={t("settings.quiet.label")}
              help={t("settings.quiet.help")}
              checked={device.quiet}
              onChange={(on) => {
                setQuiet(on);
                setDevice((now) => ({ ...now, quiet: on }));
              }}
            />
            <SwitchRow
              label={t("settings.vibration.label")}
              help={t("settings.vibration.help")}
              checked={prefs.vibration ?? true}
              onChange={(vibration) => void save({ vibration })}
            />
            <SelectRow label={t("settings.labelSize.label")} help={t("settings.labelSize.help")}>
              {(ids) => (
                <select
                  id={ids.name}
                  aria-describedby={ids.help}
                  value={prefs.boardLabelSizePx}
                  onChange={(event) => void save({ boardLabelSizePx: Number(event.target.value) })}
                >
                  <option value={12}>{t("settings.labelSize.small")}</option>
                  <option value={14}>{t("settings.labelSize.standard")}</option>
                  <option value={18}>{t("settings.labelSize.large")}</option>
                  <option value={24}>{t("settings.labelSize.xlarge")}</option>
                </select>
              )}
            </SelectRow>
            <SelectRow label={t("settings.routing.label")} help={t("settings.routing.help")}>
              {(ids) => (
                <select
                  id={ids.name}
                  aria-describedby={ids.help}
                  value={prefs.routing}
                  onChange={(event) =>
                    void save({ routing: event.target.value as ApiTypes["RoutingStyle"] })
                  }
                >
                  <option value="trace">{t("settings.routing.trace")}</option>
                  <option value="orthogonal">{t("settings.routing.orthogonal")}</option>
                  <option value="direct">{t("settings.routing.direct")}</option>
                </select>
              )}
            </SelectRow>
          </fieldset>
        </section>
        <LanguageSettings languages={languages} choose={chooseLanguage} />
        <KeyboardSettings
          saved={prefs.keyBindings}
          signedIn={signedIn}
          disabled={!ready}
          save={(keyBindings) => save({ keyBindings })}
          announce={setStatus}
        />
        <section id="levels" className="settings-section" aria-labelledby="levels-title">
          <h2 id="levels-title">{t("play.levels")}</h2>
          <SwitchRow
            label={t("settings.openAll.label")}
            help={t("settings.openAll.help")}
            checked={openAll}
            onChange={(value) => {
              setOpenAll(value);
              setError("");
              try {
                localStorage.setItem(OPEN_ALL, value ? "1" : "0");
                setStatus(t("settings.saved.device"));
              } catch {
                setOpenAll(!value);
                setError(t("settings.storageBlocked"));
              }
            }}
          />
        </section>
        {signedIn && user && (
          <>
            <SecuritySettings key={user.id} user={user} />
            <NotificationSettings
              key={`notices-${user.id}`}
              user={user}
              saved={setSettings}
              levels={noticeLevels}
            />
            <WeeklyGoalSettings key={`goal-${user.id}`} userId={user.id} saved={setStatus} />
            <FriendsSettings key={`friends-${user.id}`} userId={user.id} />
            <PrivacySettings
              key={`privacy-${user.id}`}
              user={user}
              duelMatchmaking={prefs.duelMatchmaking}
              setDuelMatchmaking={(checked) => void save({ duelMatchmaking: checked })}
              saved={setStatus}
            />
          </>
        )}
        <DiscordSettings key={`discord-${user?.id ?? "guest"}`} userId={user?.id} />
        <TelegramSettings key={user?.id ?? "guest"} userId={user?.id} />
        <section
          id={signedIn ? "device" : "data"}
          className="settings-section"
          aria-labelledby="data-title"
        >
          <h2 id="data-title">
            {signedIn ? t("settings.device.title") : t("settings.data.title")}
          </h2>
          <p className="settings-lead">
            {accountsEnabled ? t("settings.data.leadAccount") : t("settings.data.leadLocal")}
          </p>
          <dl className="settings-stored">
            <div className="setting-row">
              <dt className="setting-name">{t("settings.stored.progress")}</dt>
              <dd>
                {stored
                  ? counted("settings.stored.passed", stored.passed)
                  : t("settings.stored.progressEmpty")}
              </dd>
            </div>
            <div className="setting-row">
              <dt className="setting-name">{t("settings.stored.sandbox")}</dt>
              <dd>
                {stored
                  ? counted("settings.stored.boards", stored.boards)
                  : t("settings.stored.boardsEmpty")}
                {stored && stored.boards > 0 && (
                  <a className="settings-link" href="/boards">
                    {t("settings.stored.myBoards")}
                  </a>
                )}
              </dd>
            </div>
            <div className="setting-row">
              <dt className="setting-name">{t("nav.settings")}</dt>
              <dd>{t("settings.stored.prefs")}</dd>
            </div>
          </dl>
          <p className="setting-help">{t("settings.stored.delete")}</p>
          <InstallAction minWins={0} />
        </section>
        <p className="settings-status" role="status" aria-label={t("settings.status")}>
          {status && (
            <>
              <Icon name="pass" />
              {status}
            </>
          )}
        </p>
      </div>
      {/* The shared sign-in control loads the sheet on request, shows a Reload message
          when it cannot load, and finishes a two-factor return (#signin=2fa). */}
      {accountsEnabled && (
        <AccountControl
          external={{ request: signin, returnFocus: focusSignIn }}
          managePlayer={false}
          recovery={false}
        />
      )}
    </div>
  );
}
