// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { PlannerMessage as Message } from "./planner-actions";

interface PlannerMessageProps {
  readonly message: Message;
  readonly onCancel: () => void;
}

/** The result of the last action, with `Overwrite` when an export waits for it. */
function PlannerMessage({ message, onCancel }: PlannerMessageProps): JSX.Element {
  const { overwrite } = message;
  let role = "status";
  if (message.isError) {
    role = "alert";
  }
  return (
    <div role={role} className="planner-message">
      <p>{message.text}</p>
      {overwrite !== undefined && (
        <div className="import-actions">
          <button
            type="button"
            onClick={() => {
              void overwrite();
            }}
          >
            Overwrite
          </button>
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
        </div>
      )}
    </div>
  );
}

export { PlannerMessage };
