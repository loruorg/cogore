import { type ReactNode, useId } from "react";

/** A DIP switch. The whole row is the click target. */
export function SwitchRow({
  label,
  help,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  help?: ReactNode;
  checked: boolean;
  disabled?: boolean;
  onChange: (value: boolean) => void;
}) {
  const id = useId();
  return (
    <label className="setting-row" data-disabled={disabled || undefined}>
      <span className="setting-text">
        <span className="setting-name" id={`${id}-name`}>
          {label}
        </span>
        {help && (
          <span className="setting-help" id={`${id}-help`}>
            {help}
          </span>
        )}
      </span>
      <span className="dip">
        <input
          type="checkbox"
          checked={checked}
          disabled={disabled}
          aria-labelledby={`${id}-name`}
          aria-describedby={help ? `${id}-help` : undefined}
          onChange={(event) => onChange(event.target.checked)}
        />
        <span className="dip-slot" aria-hidden="true" />
      </span>
    </label>
  );
}
