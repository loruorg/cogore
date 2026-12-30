import type { MessageKey } from "@cogore/i18n";
import { accountsEnabled, challengesEnabled } from "./features";

/** Set by `optional-routes.mjs`: every route pattern this build makes. */
declare const __COGORE_BUILT_ROUTES__: readonly string[] | undefined;

const builtRoutes: ReadonlySet<string> = new Set(
  typeof __COGORE_BUILT_ROUTES__ === "undefined" ? [] : __COGORE_BUILT_ROUTES__,
);

/** True when this build makes a page for the route pattern (`/ranks`, `/room/[id]`). */
export function routeBuilt(pattern: string): boolean {
  return builtRoutes.has(pattern);
}

type Condition =
  | { always: true }
  | { feature: "accounts" | "challenges"; on: boolean }
  | { route: string };

export interface NavPad {
  id: NavId;
  label: MessageKey;
  href: string;
  /** The pad shows only when this holds in the current build. */
  when: Condition;
  /** `bar`: the four main places. `menu`: only in the menu sheet. `end`: the account control. */
  place: "bar" | "menu" | "end";
  /** The column of the menu sheet. The account control stands below both. */
  column?: "study" | "play";
  /** The menu names a place more exactly than the bar. */
  menuLabel?: MessageKey;
}

export const navIds = [
  "paths",
  "courses",
  "review",
  "interview",
  "play",
  "run",
  "lessons",
  "labs",
  "train",
  "drills",
  "estimate",
  "workshops",
  "code",
  "daily",
  "challenges",
  "ranks",
  "sandbox",
  "blog",
  "account",
  "settings",
] as const;
export type NavId = (typeof navIds)[number];
/** Older page ids that still name a pad. */
const aliases = { levels: "play" } as const satisfies Record<string, NavId>;
export type NavCurrent = NavId | keyof typeof aliases;

/** Paths, Review, Interview, Play. The menu and the footer hold the rest. */
export const navPads: readonly NavPad[] = [
  {
    id: "paths",
    label: "nav.paths",
    href: "/paths",
    when: { route: "/paths" },
    place: "bar",
    column: "study",
  },
  {
    id: "courses",
    label: "nav.courses",
    href: "/courses",
    when: { route: "/courses" },
    place: "menu",
    column: "study",
  },
  {
    id: "lessons",
    label: "nav.lessons",
    href: "/lessons",
    when: { route: "/lessons" },
    place: "menu",
    column: "study",
  },
  {
    id: "review",
    label: "nav.review",
    href: "/review",
    when: { route: "/review" },
    place: "bar",
    column: "study",
  },
  {
    id: "labs",
    label: "nav.labs",
    href: "/labs",
    when: { route: "/labs" },
    place: "menu",
    column: "study",
  },
  {
    id: "drills",
    label: "nav.drills",
    href: "/drills",
    when: { route: "/drills" },
    place: "menu",
    column: "study",
  },
  {
    id: "workshops",
    label: "nav.workshops",
    href: "/workshops",
    when: { route: "/workshops" },
    place: "menu",
    column: "study",
  },
  {
    id: "code",
    label: "footer.code",
    href: "/code",
    when: { route: "/code" },
    place: "menu",
    column: "study",
  },
  {
    id: "interview",
    label: "nav.interview",
    href: "/interview",
    when: { route: "/interview" },
    place: "bar",
    column: "study",
  },
  {
    id: "blog",
    label: "footer.blog",
    href: "/blog",
    when: { route: "/blog" },
    place: "menu",
    column: "study",
  },
  {
    id: "train",
    label: "nav.train",
    href: "/train",
    when: { route: "/train" },
    place: "menu",
    column: "play",
  },
  {
    id: "run",
    label: "nav.run",
    href: "/run",
    when: { route: "/run" },
    place: "menu",
    column: "play",
  },
  {
    id: "estimate",
    label: "nav.estimate",
    href: "/estimate",
    when: { route: "/estimate" },
    place: "menu",
    column: "play",
  },
  {
    id: "play",
    label: "nav.play",
    href: "/map",
    when: { always: true },
    place: "bar",
    column: "play",
    menuLabel: "nav.map",
  },
  {
    id: "daily",
    label: "nav.daily",
    href: "/daily",
    when: { route: "/daily" },
    place: "menu",
    column: "play",
  },
  {
    id: "challenges",
    label: "nav.challenges",
    href: "/challenges",
    when: { route: "/challenges" },
    place: "menu",
    column: "play",
  },
  {
    id: "sandbox",
    label: "nav.sandbox",
    href: "/sandbox",
    when: { always: true },
    place: "menu",
    column: "play",
  },
  {
    id: "ranks",
    label: "nav.ranks",
    href: "/ranks",
    when: { route: "/ranks" },
    place: "menu",
    column: "play",
  },
  {
    id: "account",
    label: "nav.account",
    href: "/settings#account",
    when: { feature: "accounts", on: true },
    place: "end",
  },
  // With no accounts, Settings holds the device choices and takes the end slot.
  {
    id: "settings",
    label: "nav.settings",
    href: "/settings",
    when: { feature: "accounts", on: false },
    place: "end",
  },
];

const switches = { accounts: accountsEnabled, challenges: challengesEnabled };

function holds(condition: Condition): boolean {
  if ("always" in condition) return true;
  if ("feature" in condition) return switches[condition.feature] === condition.on;
  return routeBuilt(condition.route);
}

/** The pads of this build, in order. */
export function visiblePads(): NavPad[] {
  return navPads.filter((pad) => holds(pad.when));
}

/** The pad to mark as the current page. The account pad also stands for Settings. */
export function currentPad(current: NavCurrent | undefined): NavId | undefined {
  if (!current) return undefined;
  const id: NavId =
    current in aliases ? aliases[current as keyof typeof aliases] : (current as NavId);
  if (id === "settings" && accountsEnabled) return "account";
  return id;
}

export interface FooterLink {
  label: MessageKey;
  href: string;
}
export const communityLinks = [
  { label: "footer.telegram", href: "https://t.me/cogore", about: "integrations.telegram" },
  {
    label: "footer.discord",
    href: "https://discord.gg/K24QTg5nsn",
    about: "integrations.discord",
  },
] as const satisfies readonly (FooterLink & { about: MessageKey })[];

export interface FooterGroup {
  id: "study" | "play" | "project" | "legal";
  label: MessageKey;
  links: FooterLink[];
}

/** Footer link rows. A link shows only when its page is built; empty rows hide. */
export function footerGroups(): FooterGroup[] {
  const when = (pattern: string, link: FooterLink) => (routeBuilt(pattern) ? [link] : []);
  const groups: FooterGroup[] = [
    {
      id: "study",
      label: "footer.rowStudy",
      links: [
        ...when("/paths", { label: "nav.paths", href: "/paths" }),
        ...when("/courses", { label: "nav.courses", href: "/courses" }),
        ...when("/lessons", { label: "nav.lessons", href: "/lessons" }),
        ...when("/train", { label: "nav.train", href: "/train" }),
        ...when("/labs", { label: "nav.labs", href: "/labs" }),
        ...when("/review", { label: "nav.review", href: "/review" }),
        ...when("/drills", { label: "nav.drills", href: "/drills" }),
        ...when("/estimate", { label: "nav.estimate", href: "/estimate" }),
        ...when("/interview", { label: "nav.interview", href: "/interview" }),
        ...when("/workshops", { label: "nav.workshops", href: "/workshops" }),
        ...when("/code", { label: "footer.code", href: "/code" }),
        ...when("/tools", { label: "footer.tools", href: "/tools" }),
        ...when("/glossary", { label: "footer.glossary", href: "/glossary" }),
        ...when("/decks", { label: "decks.title", href: "/decks" }),
      ],
    },
    {
      id: "play",
      label: "footer.rowPlay",
      links: [
        { label: "nav.map", href: "/map" },
        ...when("/run", { label: "nav.run", href: "/run" }),
        ...when("/daily", { label: "nav.daily", href: "/daily" }),
        ...when("/challenges", { label: "nav.challenges", href: "/challenges" }),
        ...when("/ranks", { label: "nav.ranks", href: "/ranks" }),
        { label: "nav.sandbox", href: "/sandbox" },
        ...when("/learn", { label: "footer.concepts", href: "/learn" }),
        ...when("/vs", { label: "footer.comparisons", href: "/vs" }),
        ...when("/numbers", { label: "footer.numbers", href: "/numbers" }),
      ],
    },
    {
      id: "project",
      label: "footer.rowProject",
      links: [
        ...when("/about", { label: "footer.about", href: "/about" }),
        ...when("/pricing", { label: "footer.pricing", href: "/pricing" }),
        ...when("/blog", { label: "footer.blog", href: "/blog" }),
        ...when("/guides", { label: "footer.guides", href: "/guides" }),
        ...when("/integrations", { label: "integrations.title", href: "/integrations" }),
        ...when("/open-source", { label: "footer.openSource", href: "/open-source" }),
        ...when("/press", { label: "footer.press", href: "/press" }),
        ...communityLinks.map(({ label, href }) => ({ label, href })),
        { label: "nav.settings", href: "/settings" },
        { label: "footer.assistants", href: "/llms.txt" },
      ],
    },
    {
      id: "legal",
      label: "footer.rowLegal",
      links: [
        ...when("/privacy", { label: "footer.privacy", href: "/privacy" }),
        ...when("/terms", { label: "footer.terms", href: "/terms" }),
      ],
    },
  ];
  return groups.filter((group) => group.links.length > 0);
}
