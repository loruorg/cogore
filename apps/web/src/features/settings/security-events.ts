import type { MessageKey } from "@cogore/i18n";
import type { Translate } from "../../lib/i18n-core";

/** The event kinds that the API writes to the security log, each with its catalog label. */
export const eventLabels = {
  signin: "settings.security.event.signin",
  "totp.enabled": "settings.security.event.totp.enabled",
  "totp.disabled": "settings.security.event.totp.disabled",
  "passkey.registered": "settings.security.event.passkey.registered",
  "passkey.removed": "settings.security.event.passkey.removed",
  "recovery_codes.regenerated": "settings.security.event.recovery_codes.regenerated",
  "recovery_code.used": "settings.security.event.recovery_code.used",
  "mfa.locked": "settings.security.event.mfa.locked",
  "github.linked": "settings.security.event.github.linked",
  "github.unlinked": "settings.security.event.github.unlinked",
  "email.changed": "settings.security.event.email.changed",
  "account_deletion.scheduled": "settings.security.event.account_deletion.scheduled",
  "account_recovery.started": "settings.security.event.account_recovery.started",
  "account_recovery.cancelled": "settings.security.event.account_recovery.cancelled",
  "account_recovery.completed": "settings.security.event.account_recovery.completed",
  "role.admin_granted": "settings.security.event.role.admin_granted",
  "role.admin_removed": "settings.security.event.role.admin_removed",
  "moderation.auto_hide": "settings.security.event.moderation.auto_hide",
  "moderation.resolve": "settings.security.event.moderation.resolve",
  "daily.approve": "settings.security.event.daily.approve",
  "daily.override": "settings.security.event.daily.override",
  "daily.regenerate": "settings.security.event.daily.regenerate",
} as const satisfies Record<string, MessageKey>;

const fallback = "settings.security.event.other" satisfies MessageKey;

/** The label of one security event. A kind that is not known gets a plain label. */
export function eventLabel(kind: string, t: Translate): string {
  return t(
    Object.hasOwn(eventLabels, kind) ? eventLabels[kind as keyof typeof eventLabels] : fallback,
  );
}
