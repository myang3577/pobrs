// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useRef } from "react";
import type { BuildSenderProps } from "./use-build-sender";
import { ImportCodeBox } from "./code/ImportCodeBox";
import type { ImportCodeLinks } from "./code/use-import-code";
import { ImportModeSelect } from "./ImportModeSelect";
import { ImportToBuildModal } from "./ImportToBuildModal";
import type { JSX } from "react";
import { useBuildSender } from "./use-build-sender";
import { useImportCode } from "./code/use-import-code";
import { useImportMode } from "./import-mode";

interface BuildInputFormProps extends BuildSenderProps {
  readonly links: ImportCodeLinks;
  /** Whether the build has a saved file, which "Import to this build" replaces. */
  readonly hasSavedFile: boolean;
  /** Whether the import box takes the focus, as upstream Ctrl+I does. */
  readonly focus: boolean;
  readonly onFocused: () => void;
  readonly onClearError: () => void;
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

/** The label of the Import button, which upstream changes while it downloads a build. */
function importLabel(fetching: boolean): string {
  if (fetching) {
    return "Retrieving paste..";
  }
  return "Import";
}

/**
 * The import part of upstream "Build Sharing": the box for a share code or a build site link,
 * the import mode, and Import. A link downloads the build at once, as upstream.
 */
function BuildInputForm(props: BuildInputFormProps): JSX.Element {
  const { links, hasSavedFile, focus, onFocused, onClearError } = props;
  const code = useImportCode(links);
  const [mode, setMode] = useImportMode(hasSavedFile);
  const sender = useBuildSender(props, mode);
  const areaRef = useFocusRequest(focus, onFocused);

  async function importCode(): Promise<void> {
    const imported = await code.read();
    if (imported !== undefined) {
      sender.send(imported);
    }
  }

  return (
    <>
      <form
        className="import-code-form"
        onSubmit={(event) => {
          event.preventDefault();
          if (!code.fetching) {
            onClearError();
            void importCode();
          }
        }}
      >
        <ImportCodeBox
          ref={areaRef}
          label="To import a build, enter URL or code here:"
          code={code}
        />
        <div className="import-actions">
          <ImportModeSelect mode={mode} hasSavedFile={hasSavedFile} onChange={setMode} />
          <button type="submit" disabled={code.state?.valid !== true || code.fetching}>
            {importLabel(code.fetching)}
          </button>
        </div>
      </form>
      {sender.notice !== "" && (
        <p role="status" className="banner info">
          {sender.notice}
        </p>
      )}
      {sender.confirming && (
        <ImportToBuildModal onImport={sender.handleConfirm} onClose={sender.handleCancel} />
      )}
    </>
  );
}

export { BuildInputForm };
export type { BuildInputFormProps };
