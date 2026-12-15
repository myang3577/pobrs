// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";
import { useState } from "react";

interface ResetTreeControlProps {
  readonly game: Game;
  /** Unallocates all nodes except the class starts. */
  readonly onReset: () => void;
  /** Removes every tattoo. Only `PoE` 1 has the button. */
  readonly onRemoveTattoos: (() => void) | undefined;
}

/** The texts of the button and the popup of upstream `TreeTab` for each game. */
const RESET_TEXTS = {
  poe1: {
    reset: "Reset Tree",
    title: "Reset Tree/Tattoos",
    warning: "Warning: resetting your passive tree or removing all tattoos cannot be undone.",
  },
  poe2: {
    reset: "Reset",
    title: "Reset Tree",
    warning: "Warning: resetting your passive tree cannot be undone.",
  },
} as const;

/** The reset button of upstream `TreeTab`. It opens a popup that asks before the reset. */
function ResetTreeControl({ game, onReset, onRemoveTattoos }: ResetTreeControlProps): JSX.Element {
  const [open, setOpen] = useState(false);
  const texts = RESET_TEXTS[game];
  function close(): void {
    setOpen(false);
  }
  return (
    <>
      <button
        type="button"
        onClick={() => {
          setOpen(true);
        }}
      >
        {texts.title}
      </button>
      {open && (
        <Modal title={texts.title} onClose={close} closeButton={false}>
          <p>{texts.warning}</p>
          <div className="modal-actions">
            <button
              type="button"
              onClick={() => {
                onReset();
                close();
              }}
            >
              {texts.reset}
            </button>
            {game === "poe1" && onRemoveTattoos !== undefined && (
              <button
                type="button"
                onClick={() => {
                  onRemoveTattoos();
                  close();
                }}
              >
                Remove All Tattoos
              </button>
            )}
            <button type="button" onClick={close}>
              Cancel
            </button>
          </div>
        </Modal>
      )}
    </>
  );
}

export { ResetTreeControl };
