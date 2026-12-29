import type { BoardModel, PortChoice } from "@cogore/board";
import { useState } from "react";

export interface BoardPortLabels {
  title(type: string, port: string): string;
  description(type: string, port: string): string;
  rule: string;
  reply: string;
  limit: string;
}
/** Every route is an explicit pair. Native rules remain the final authority. */
export function QueuePorts({
  model,
  from,
  to,
  labels,
  partTitle,
  connect,
  action,
  disabled,
}: {
  model: BoardModel;
  from: string;
  to: string;
  labels: BoardPortLabels;
  partTitle: (type: string, id?: string) => string;
  connect: (choice: PortChoice) => void;
  action: string;
  disabled: boolean;
}) {
  const choices = model.connectionChoices(from, to);
  const [selected, setSelected] = useState("");
  const source = model.scene.nodes.get(from),
    target = model.scene.nodes.get(to);
  if (!source || !target) return null;
  const key = (choice: PortChoice) => `${choice.from}:${choice.to}:${choice.protocol}`;
  return (
    <div className="queue-port-picker">
      <p>{labels.rule}</p>
      <p>
        {labels.reply} {labels.limit}
      </p>
      {choices.map((choice) => (
        <label key={key(choice)} className="queue-port-choice">
          <input
            type="radio"
            name={`queue-ports-${from}-${to}`}
            value={key(choice)}
            checked={selected === key(choice)}
            disabled={disabled}
            onChange={() => setSelected(key(choice))}
          />
          <span>
            <strong>
              {partTitle(source.type, from)}: {labels.title(source.type, choice.from)}
            </strong>
            <span>{labels.description(source.type, choice.from)}</span>
            <strong>
              {partTitle(target.type, to)}: {labels.title(target.type, choice.to)}
            </strong>
            <span>{labels.description(target.type, choice.to)}</span>
          </span>
        </label>
      ))}
      {choices.some((choice) => key(choice) === selected) && (
        <button
          type="button"
          disabled={disabled}
          onClick={() => {
            const choice = choices.find((item) => key(item) === selected);
            if (choice) connect(choice);
          }}
        >
          {action}
        </button>
      )}
    </div>
  );
}
