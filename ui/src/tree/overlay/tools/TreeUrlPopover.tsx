// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and DOM events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useExportedTreeUrl, useTreeUrlImport } from "./use-tree-url";
import type { JSX } from "react";
import type { TreeUrlImportState } from "./use-tree-url";
import { useState } from "react";

interface TreeUrlPopoverProps {
  readonly buildRevision: number;
  readonly onExportUrl: () => Promise<string>;
  readonly onImportUrl: (url: string, title: string) => Promise<string | undefined>;
}

/** The name and URL of a new tree spec. */
function renderImportRow(importer: TreeUrlImportState, onImport: () => void): JSX.Element {
  return (
    <div className="tree-url-row">
      <label className="tree-url-field">
        New tree name
        <input
          type="text"
          value={importer.title}
          disabled={importer.importing}
          onChange={(event) => {
            importer.setTitle(event.target.value);
          }}
        />
      </label>
      <label className="tree-url-field">
        Import URL
        <input
          type="text"
          aria-label="Import tree URL"
          placeholder="Paste a pathofexile.com, poeplanner.com, or poeskilltree.com tree link"
          value={importer.input}
          disabled={importer.importing}
          onChange={(event) => {
            importer.setInput(event.target.value);
          }}
        />
      </label>
      <button type="button" disabled={importer.importing} onClick={onImport}>
        Import
      </button>
    </div>
  );
}

/** Compact popover for exporting and importing official passive skill tree URLs. */
function TreeUrlPopover({
  buildRevision,
  onExportUrl,
  onImportUrl,
}: TreeUrlPopoverProps): JSX.Element {
  const [open, setOpen] = useState(false);
  const exported = useExportedTreeUrl(open, buildRevision, onExportUrl);
  const importer = useTreeUrlImport(onImportUrl);

  async function handleImportClick(): Promise<void> {
    if (await importer.handleImport()) {
      exported.resetCopied();
    }
  }

  return (
    <div className="tree-url-tool">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => {
          setOpen((prev) => !prev);
          exported.resetCopied();
          importer.resetMessages();
        }}
      >
        Tree URL
      </button>
      {open && (
        <div className="tree-url-popover" role="region" aria-label="Tree URL tools">
          <div className="tree-url-row">
            <label className="tree-url-field">
              Export URL
              <input
                type="text"
                readOnly
                aria-label="Exported tree URL"
                value={exported.url}
                placeholder="Exporting..."
              />
            </label>
            <button
              type="button"
              onClick={() => {
                void exported.handleCopy();
              }}
            >
              {exported.copied && "Copied"}
              {!exported.copied && "Copy Tree URL"}
            </button>
          </div>
          {exported.error !== "" && (
            <p className="error" role="alert">
              {exported.error}
            </p>
          )}
          {exported.copyError !== "" && (
            <p className="error" role="alert">
              {exported.copyError}
            </p>
          )}
          {renderImportRow(importer, () => {
            void handleImportClick();
          })}
          {importer.error !== "" && (
            <p className="error" role="alert">
              {importer.error}
            </p>
          )}
          {importer.notice !== "" && (
            <p className="muted" role="status">
              {importer.notice}
            </p>
          )}
        </div>
      )}
    </div>
  );
}

export { TreeUrlPopover };
