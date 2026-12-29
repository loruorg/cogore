import type { ApiTypes } from "../../lib/api";
import { usePrivacyWords } from "../settings/privacy-words";

/** True when the API asks for the sign-up answer "I am 16 or older". */
export function ageRequired(value: { error?: unknown; response: Response }): boolean {
  return (
    value.response.status === 409 &&
    (value.error as ApiTypes["Problem"] | undefined)?.code === "auth.age_required"
  );
}

/**
 * The one sign-up question. Cogore keeps only the time of the answer.
 * Guests play with no account and no question.
 */
export function AgeCheck({
  checked,
  onChange,
  disabled,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  disabled?: boolean;
}) {
  const t = usePrivacyWords();
  return (
    <div className="age-check">
      <label className="check-row">
        <input
          type="checkbox"
          name="ageConfirmed"
          required
          checked={checked}
          disabled={disabled}
          onChange={(event) => onChange(event.target.checked)}
        />
        <span>{t("auth.age.confirm")}</span>
      </label>
      <p className="auth-footnote">{t("auth.age.private")}</p>
    </div>
  );
}
