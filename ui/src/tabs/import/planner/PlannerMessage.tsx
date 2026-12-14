// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { PlannerMessage as Message } from "./planner-actions";
import { Modal } from "../../../header/modals/Modal";

interface PlannerMessageProps {
  readonly message: Message;
  readonly onClose: () => void;
}

/**
 * The popup of upstream with the result of the last action: Ok, or Overwrite and Cancel when an
 * export waits for the answer.
 */
function PlannerMessage({ message, onClose }: PlannerMessageProps): JSX.Element {
  const { overwrite } = message;
  let role = "status";
  if (message.isError) {
    role = "alert";
  }
  return (
    <Modal title={message.title} onClose={onClose}>
      <div role={role} className="planner-message">
        <p>{message.text}</p>
      </div>
      <div className="modal-actions">
        {overwrite !== undefined && (
          <>
            <button
              type="button"
              onClick={() => {
                void overwrite();
              }}
            >
              Overwrite
            </button>
            <button type="button" onClick={onClose}>
              Cancel
            </button>
          </>
        )}
        {overwrite === undefined && (
          <button type="button" onClick={onClose}>
            Ok
          </button>
        )}
      </div>
    </Modal>
  );
}

export { PlannerMessage };
