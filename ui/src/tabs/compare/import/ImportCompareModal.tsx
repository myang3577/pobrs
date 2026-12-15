// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildFileCommands, BuildLink, ComparedBuilds, Game } from "../../../backend/types";
import { CompareFolderList } from "./CompareFolderList";
import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";
import type { SavedBuilds } from "../../../state/saved-builds/use-saved-builds";
import { errorMessage } from "../../../backend/ipc";
import { useState } from "react";

interface ImportCompareModalProps {
  readonly game: Game;
  readonly links: Pick<BuildFileCommands, "downloadBuildLink" | "findBuildLink">;
  readonly savedBuilds: SavedBuilds;
  /** Shows the compared builds after an import. */
  readonly onAdded: (view: ComparedBuilds) => void;
  /** Adds build XML or a build code with a name. */
  readonly onAddCode: (code: string, label: string) => Promise<ComparedBuilds>;
  /** Adds a saved build. */
  readonly onAddSaved: (name: string) => Promise<ComparedBuilds>;
  readonly onClose: () => void;
}

async function findLink(
  links: ImportCompareModalProps["links"],
  text: string,
): Promise<BuildLink | undefined> {
  try {
    return await links.findBuildLink(text);
  } catch {
    // Text that is not a link is a build code.
    return undefined;
  }
}

function nameOr(name: string, fallback: string): string {
  if (name.trim() === "") {
    return fallback;
  }
  return name.trim();
}

/** Upstream's "Import Comparison Build" popup and its "Import from Folder" list. */
function ImportCompareModal(props: ImportCompareModalProps): JSX.Element {
  const { links, onAdded, onAddCode, onAddSaved, onClose } = props;
  const [input, setInput] = useState("");
  const [name, setName] = useState("");
  const [state, setState] = useState("");
  const [folder, setFolder] = useState(false);

  async function add(action: () => Promise<ComparedBuilds>): Promise<void> {
    try {
      onAdded(await action());
      onClose();
    } catch (error) {
      setState(errorMessage(error));
    }
  }
  async function importInput(): Promise<void> {
    const text = input.trim();
    if (text === "") {
      return;
    }
    const link = await findLink(links, text);
    if (link === undefined) {
      await add(async () => onAddCode(text, nameOr(name, "Imported build")));
      return;
    }
    setState("Downloading...");
    await add(async () =>
      onAddCode(await links.downloadBuildLink(text), nameOr(name, `Imported from ${link.site}`)),
    );
  }

  if (folder) {
    return (
      <Modal title="Import from Folder" onClose={onClose} closeButton={false}>
        <CompareFolderList
          game={props.game}
          savedBuilds={props.savedBuilds}
          onOpen={(path) => {
            void add(async () => onAddSaved(path));
          }}
          onClose={onClose}
        />
        {state !== "" && <p role="alert">{state}</p>}
      </Modal>
    );
  }
  return (
    <Modal title="Import Comparison Build" onClose={onClose}>
      <form
        className="compare-import"
        onSubmit={(event) => {
          event.preventDefault();
          void importInput();
        }}
      >
        <label className="compare-import-field">
          Paste a build code or URL to import as comparison:
          <input
            aria-label="Build code or URL"
            value={input}
            onChange={(event) => {
              setInput(event.target.value);
            }}
          />
        </label>
        <input
          aria-label="Name"
          placeholder="Name (optional)"
          value={name}
          onChange={(event) => {
            setName(event.target.value);
          }}
        />
        {state !== "" && <p role="status">{state}</p>}
        <div className="row">
          <button type="submit">Import</button>
          <button
            type="button"
            onClick={() => {
              setState("");
              setFolder(true);
            }}
          >
            Import from Folder
          </button>
          <button type="button" onClick={onClose}>
            Cancel
          </button>
        </div>
      </form>
    </Modal>
  );
}

export { ImportCompareModal };
