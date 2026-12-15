// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ExportedBuild } from "../../backend/types";
import type { JSX } from "react";
import { useState } from "react";
import { writeClipboardText } from "../../shared/clipboard";

interface ExportSectionProps {
  readonly hasBuild: boolean;
  readonly exported: ExportedBuild | undefined;
  /** Whether a save exports the buffs of the build for party members ("Export Support"). */
  readonly exportSupport: boolean;
  readonly onExport: () => Promise<boolean>;
  readonly onExportSupport: (value: boolean) => void;
}

async function copied(text: string): Promise<boolean> {
  try {
    return await writeClipboardText(text);
  } catch {
    return false;
  }
}

/** The export part of upstream "Build Sharing": Generate, Export Support, the code, and Copy. */
function ExportSection({
  hasBuild,
  exported,
  exportSupport,
  onExport,
  onExportSupport,
}: ExportSectionProps): JSX.Element {
  // The export that Copy took. As upstream, a copy empties the code box.
  const [taken, setTaken] = useState<ExportedBuild>();
  let code = "";
  if (exported !== undefined && exported !== taken) {
    code = exported.share_code;
  }
  async function copy(): Promise<void> {
    if (await copied(code)) {
      setTaken(exported);
    }
  }
  return (
    <>
      <div className="import-actions">
        <span>Generate a code to share this build with other Path of Building users:</span>
        <button
          type="button"
          disabled={!hasBuild}
          onClick={() => {
            void onExport();
          }}
        >
          Generate
        </button>
        <label
          className="check"
          title="This is for party play, to export support character, it enables the exporting of auras, curses and modifiers to the enemy"
        >
          Export Support
          <input
            type="checkbox"
            disabled={!hasBuild}
            checked={exportSupport}
            onChange={(event) => {
              onExportSupport(event.target.checked);
            }}
          />
        </label>
      </div>
      <div className="import-actions">
        <input
          type="text"
          readOnly
          aria-label="Code"
          placeholder="Code"
          disabled={code === ""}
          value={code}
          onFocus={(event) => {
            event.target.select();
          }}
        />
        <button
          type="button"
          disabled={code === ""}
          onClick={() => {
            void copy();
          }}
        >
          Copy
        </button>
      </div>
    </>
  );
}

export { ExportSection };
