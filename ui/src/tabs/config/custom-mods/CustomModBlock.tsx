// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, CustomModBlockView, IpcClient } from "../../../backend/types";
import type { KeyedModBlock as DraftBlock } from "../../../state/use-tab-drafts";
import type { JSX } from "react";
import { StatDiffSection } from "../../../shared/StatDiffSection";
import { useBlockPreview } from "./use-block-preview";
import { useState } from "react";
import { withKeys } from "../../../shared/with-keys";

interface CustomModBlockProps {
  readonly block: DraftBlock;
  readonly index: number;
  readonly build: BuildView;
  readonly previewCustomModBlock: IpcClient["previewCustomModBlock"];
  readonly lineSupported: (line: string) => boolean | undefined;
  readonly onUpdate: (patch: Partial<CustomModBlockView>) => void;
  readonly onDelete: () => void;
  readonly onOpenBrowser: () => void;
}

function blockLabelOf(block: DraftBlock, index: number): string {
  const trimmed = block.title.trim();
  if (trimmed !== "") {
    return trimmed;
  }
  return `Group ${index + 1}`;
}

function lineStatus(
  line: string,
  supported: boolean | undefined,
): "empty" | "pending" | "supported" | "unsupported" {
  if (line.trim() === "") {
    return "empty";
  }
  if (supported === true) {
    return "supported";
  }
  if (supported === false) {
    return "unsupported";
  }
  return "pending";
}

function diffHeading(enabled: boolean): string {
  if (enabled) {
    return "Disabling this group will give you";
  }
  return "Enabling this group will give you";
}

function previewIndex(hovered: boolean, text: string, index: number): number | undefined {
  if (hovered && text.trim() !== "") {
    return index;
  }
  return undefined;
}

function lineSuffix(position: number, lastIndex: number): string {
  if (position < lastIndex) {
    return "\n";
  }
  return "";
}

function renderHighlightedLines(
  text: string,
  lineSupported: (line: string) => boolean | undefined,
): readonly JSX.Element[] {
  const keyed = withKeys(text.split("\n"), (line) => line);
  const lastIndex = keyed.length - 1;
  return keyed.map(({ key, item: line }, position) => (
    <span key={key} className="custom-mod-line" data-status={lineStatus(line, lineSupported(line))}>
      {line}
      {lineSuffix(position, lastIndex)}
    </span>
  ));
}

/**
 * One custom modifier group matching upstream `CustomModBlockControl` (`ConfigTab.lua:26-98`):
 * `[X] [Title] [Add Mod] [Checkbox]` above a resizable editor with per-line parse highlighting.
 */
function CustomModBlock({
  block,
  index,
  build,
  previewCustomModBlock,
  lineSupported,
  onUpdate,
  onDelete,
  onOpenBrowser,
}: CustomModBlockProps): JSX.Element {
  const [hovered, setHovered] = useState(false);
  const label = blockLabelOf(block, index);
  const deltas = useBlockPreview({
    build,
    enabled: !block.enabled,
    index: previewIndex(hovered, block.text, index),
    load: previewCustomModBlock,
  });
  function showHover(): void {
    setHovered(true);
  }
  function hideHover(): void {
    setHovered(false);
  }

  return (
    <div className="custom-mod-block" data-testid={`custom-mod-block-${index}`}>
      <div className="custom-mod-header">
        <button
          type="button"
          className="custom-mod-delete"
          aria-label={`Delete ${label}`}
          onClick={onDelete}
        >
          X
        </button>
        <input
          type="text"
          className="custom-mod-title"
          aria-label={`Group ${index + 1} title`}
          value={block.title}
          onChange={(event) => {
            onUpdate({ title: event.target.value });
          }}
        />
        <button type="button" className="custom-mod-add" onClick={onOpenBrowser}>
          Add Mod
        </button>
        <span
          className="custom-mod-enable"
          onMouseEnter={showHover}
          onMouseLeave={hideHover}
          onFocus={showHover}
          onBlur={hideHover}
        >
          <input
            type="checkbox"
            aria-label={`Enable ${label}`}
            checked={block.enabled}
            onChange={(event) => {
              onUpdate({ enabled: event.target.checked });
            }}
          />
          {hovered && deltas !== undefined && deltas.length > 0 && (
            <div className="config-option-tooltip custom-mod-tooltip" role="tooltip">
              <StatDiffSection
                heading={diffHeading(block.enabled)}
                deltas={deltas}
                className="config-option-diff"
              />
            </div>
          )}
        </span>
      </div>
      <div className="custom-mod-editor">
        <pre aria-hidden="true">
          {renderHighlightedLines(block.text, lineSupported)}
          {"\n"}
        </pre>
        <textarea
          aria-label={`${label} modifiers`}
          value={block.text}
          onChange={(event) => {
            onUpdate({ text: event.target.value });
          }}
        />
      </div>
    </div>
  );
}

export { CustomModBlock };
