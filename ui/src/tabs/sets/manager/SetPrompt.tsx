import { useCallback, useState } from "react";
import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";

type SetPromptInput =
  | {
      readonly title: string;
      readonly label: string;
      readonly initialValue: string;
      readonly save: (value: string) => Promise<boolean>;
    }
  | {
      readonly title: string;
      readonly question: string;
      readonly detail?: string | undefined;
      readonly remove: () => Promise<boolean>;
    };

interface SetPromptProps {
  readonly prompt: SetPromptInput;
  readonly onClose: () => void;
  readonly error?: string | undefined;
}

interface TextInputEvent {
  readonly currentTarget: { readonly value: string };
}

const MAX_TITLE_LENGTH = 100;

function initialValue(prompt: SetPromptInput): string {
  if ("initialValue" in prompt) {
    return prompt.initialValue;
  }
  return "";
}

async function submitPrompt(prompt: SetPromptInput, value: string): Promise<boolean> {
  if ("save" in prompt) {
    return prompt.save(value.trim());
  }
  return prompt.remove();
}

function SetPrompt({ prompt, onClose, error }: SetPromptProps): JSX.Element {
  const [value, setValue] = useState(() => initialValue(prompt));
  const [pending, setPending] = useState(false);
  const naming = "save" in prompt;
  const updateValue = useCallback((event: TextInputEvent) => {
    setValue(event.currentTarget.value);
  }, []);
  const submit = useCallback(
    (event: { readonly preventDefault: () => void }) => {
      event.preventDefault();
      async function save(): Promise<void> {
        setPending(true);
        try {
          if (await submitPrompt(prompt, value)) {
            onClose();
          }
        } finally {
          setPending(false);
        }
      }
      void save();
    },
    [onClose, prompt, value],
  );

  return (
    <Modal title={prompt.title} onClose={onClose} closeButton={false}>
      <form className="set-prompt" onSubmit={submit}>
        {naming && (
          <label>
            {prompt.label}
            <input type="text" maxLength={MAX_TITLE_LENGTH} value={value} onChange={updateValue} />
          </label>
        )}
        {"question" in prompt && <p>{prompt.question}</p>}
        {"detail" in prompt && prompt.detail !== undefined && <p>{prompt.detail}</p>}
        {error !== undefined && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <div className="modal-actions">
          <button type="submit" disabled={pending || (naming && value.trim() === "")}>
            {naming && "Save"}
            {!naming && "Delete"}
          </button>
          <button type="button" onClick={onClose}>
            Cancel
          </button>
        </div>
      </form>
    </Modal>
  );
}

export { SetPrompt };
export type { SetPromptInput };
