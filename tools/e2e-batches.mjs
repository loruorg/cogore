export const projects = ["mobile-chromium", "mobile-webkit", "desktop-chromium", "desktop-firefox"];
export const proofs = [
  { name: "reminders", label: "reminder", profile: "REMINDER_PROFILE", output: "REMINDER_OUTPUT" },
  { name: "daily", label: "Daily", profile: "DAILY_PROFILE", output: "DAILY_OUTPUT" },
  { name: "reports", label: "report", profile: "REPORT_PROFILE", output: "REPORT_OUTPUT" },
  { name: "profiles", label: "profile", profile: "PROFILE_PROFILE", output: "PROFILE_OUTPUT" },
  { name: "friends", label: "friend", profile: "FRIEND_PROFILE", output: "FRIEND_OUTPUT" },
  {
    name: "duel-rewards",
    label: "duel reward",
    profile: "DUEL_REWARD_PROFILE",
    output: "DUEL_REWARD_OUTPUT",
  },
  { name: "notices", label: "notice", profile: "NOTICES_PROFILE", output: "NOTICES_OUTPUT" },
];

export const browserBatches = [
  "pages",
  ...projects.map((project) => `offline-${project}`),
  "routing",
  "queue",
  ...projects,
  ...proofs.map(({ name }) => name),
];

export function selectBrowserBatch(options) {
  const group = options.find((option) => option.startsWith("--batch="))?.slice(8);
  const shard = options.find((option) => option.startsWith("--shard="));
  if (group === undefined) {
    for (const option of options)
      if (
        !["--accounts-only", "--work-queue-v2", "--work-queue-history"].includes(option) &&
        !option.startsWith("--config=")
      )
        throw new Error(`Unknown E2E runner option: ${option}`);
  } else {
    if (!browserBatches.includes(group) || options.length !== (shard ? 2 : 1))
      throw Error("Use a known E2E batch on its own.");
    if (shard && group !== "pages") throw Error("Only the pages batch can share servers.");
  }
  return { group, shard };
}
