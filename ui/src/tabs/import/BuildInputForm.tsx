// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useRef, useState } from "react";
import { BuildLinkModal } from "./BuildLinkModal";
import type { BuildLinkSender } from "./use-build-sender";
import { ImportModeSelect } from "./ImportModeSelect";
import { ImportToBuildModal } from "./ImportToBuildModal";
import type { JSX } from "react";
import { useBuildSender } from "./use-build-sender";
import { useImportMode } from "./import-mode";

interface BuildInputFormProps extends BuildLinkSender {
  /** Whether the build has a saved file, which "Import to this build" replaces. */
  readonly hasSavedFile: boolean;
  /** Whether the import box takes the focus, as upstream Ctrl+I does. */
  readonly focus: boolean;
  readonly onFocused: () => void;
  readonly onClearError: () => void;
  readonly onOpenXmlFile: () => Promise<void>;
}

/** Puts the focus in the import box when `focus` asks for it. */
function useFocusRequest(
  focus: boolean,
  onFocused: () => void,
): React.RefObject<HTMLTextAreaElement | null> {
  const ref = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (focus) {
      ref.current?.focus();
      onFocused();
    }
  }, [focus, onFocused]);
  return ref;
}

/**
 * The box for a pasted share code, link, or XML, its import mode, and the button that opens an
 * XML file.
 */
function BuildInputForm(props: BuildInputFormProps): JSX.Element {
  const { hasSavedFile, focus, onFocused, onClearError, onOpenXmlFile } = props;
  const [input, setInput] = useState("");
  const [mode, setMode] = useImportMode(hasSavedFile);
  const sender = useBuildSender(props, mode);
  const areaRef = useFocusRequest(focus, onFocused);
  return (
    <>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          onClearError();
          sender.submit(input);
        }}
      >
        <label>
          Build share code, link, or XML
          <textarea
            ref={areaRef}
            rows={8}
            value={input}
            placeholder="Paste a PoB share code, a link from a build site such as pobb.in, or <PathOfBuilding> XML"
            onChange={(event) => {
              setInput(event.target.value);
            }}
          />
        </label>
        <div className="import-actions">
          <ImportModeSelect mode={mode} hasSavedFile={hasSavedFile} onChange={setMode} />
          <button type="submit" disabled={input.trim() === ""}>
            Import
          </button>
          <button
            type="button"
            onClick={() => {
              void onOpenXmlFile();
            }}
          >
            Open XML file…
          </button>
        </div>
      </form>
      {sender.notice !== "" && (
        <p role="status" className="banner info">
          {sender.notice}
        </p>
      )}
      {sender.link !== undefined && (
        <BuildLinkModal
          link={sender.link}
          onDownload={async () => props.links.downloadBuildLink(input)}
          onDownloaded={sender.handleDownloaded}
          onClose={sender.handleCancel}
        />
      )}
      {sender.confirming && (
        <ImportToBuildModal onImport={sender.handleConfirm} onClose={sender.handleCancel} />
      )}
    </>
  );
}

export { BuildInputForm };
export type { BuildInputFormProps };
