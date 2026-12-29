import { useEffect, useRef } from "react";
import { useMessages } from "../../lib/i18n";
export function CodeInput({
  value,
  onChange,
  disabled = false,
}: {
  value: string;
  onChange: (code: string) => void;
  disabled?: boolean;
}) {
  const input = useRef<HTMLInputElement>(null);
  const { t } = useMessages();
  useEffect(() => {
    input.current?.focus();
  }, []);
  return (
    <label className="code-field">
      {t("auth.code.label")}
      <span className="code-sockets" aria-hidden="true">
        {[0, 1, 2, 3, 4, 5].map((i) => (
          <span key={`digit-${i}`}>{value[i] || ""}</span>
        ))}
      </span>
      <input
        ref={input}
        aria-label={t("auth.code.digits")}
        autoComplete="one-time-code"
        inputMode="numeric"
        autoCorrect="off"
        spellCheck={false}
        enterKeyHint="done"
        pattern="[0-9]{6}"
        maxLength={6}
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value.replace(/\D/g, "").slice(0, 6))}
      />
    </label>
  );
}
