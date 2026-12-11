// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { KeyedModBlock as DraftBlock, TabDrafts } from "../../state/use-tab-drafts";
import type { CustomModBlockView } from "../../backend/types";
import type { JSX } from "react";
import { useKeptDraft } from "../../state/use-tab-drafts";

interface CustomModifiersProps {
  /** Saved custom modifier blocks of the build. The parent sets a new `key` when they change. */
  readonly saved: readonly CustomModBlockView[];
  /** Keeps the unsaved blocks when a tab switch unmounts the editor. */
  readonly draftSlot: TabDrafts["customMods"];
  /** Build generation, config set, and saved blocks. A draft of another scope is stale. */
  readonly draftScope: string;
  readonly onApply: (blocks: readonly CustomModBlockView[]) => Promise<boolean>;
}

function initialDraft(saved: readonly CustomModBlockView[]): readonly DraftBlock[] {
  if (saved.length === 0) {
    return [{ enabled: true, key: 0, text: "", title: "Default" }];
  }
  return saved.map((block, index) => ({ ...block, key: index }));
}

function toPayload(draft: readonly DraftBlock[]): readonly CustomModBlockView[] {
  if (draft.length === 1) {
    const [only] = draft;
    if (only !== undefined && only.title === "Default" && only.enabled && only.text === "") {
      return [];
    }
  }
  return draft.map(({ enabled, text, title }) => ({ enabled, text, title }));
}

function blocksEqual(
  left: readonly CustomModBlockView[],
  right: readonly CustomModBlockView[],
): boolean {
  if (left.length !== right.length) {
    return false;
  }
  return left.every((block, index) => {
    const other = right[index];
    return (
      other !== undefined &&
      block.title === other.title &&
      block.enabled === other.enabled &&
      block.text === other.text
    );
  });
}

function matchesSaved(draft: readonly DraftBlock[], saved: readonly CustomModBlockView[]): boolean {
  return blocksEqual(toPayload(draft), toPayload(initialDraft(saved)));
}

function updateAt(
  draft: readonly DraftBlock[],
  index: number,
  patch: Partial<CustomModBlockView>,
): readonly DraftBlock[] {
  return draft.map((block, currentIndex) => {
    if (currentIndex === index) {
      return { ...block, ...patch };
    }
    return block;
  });
}

function blockLabelOf(block: DraftBlock, index: number): string {
  const trimmed = block.title.trim();
  if (trimmed !== "") {
    return trimmed;
  }
  return `Block ${index + 1}`;
}

function useBlocksDraft({
  saved,
  draftSlot,
  draftScope,
}: Omit<CustomModifiersProps, "onApply">): ReturnType<typeof useKeptDraft<readonly DraftBlock[]>> {
  return useKeptDraft({
    initial: () => initialDraft(saved),
    isSaved: (next) => matchesSaved(next, saved),
    scope: draftScope,
    slot: draftSlot,
  });
}

/** Multi-block custom modifier editor that preserves untouched block titles, flags, and order. */
function CustomModifiers({
  saved,
  draftSlot,
  draftScope,
  onApply,
}: CustomModifiersProps): JSX.Element {
  const [draft, setDraft] = useBlocksDraft({ draftScope, draftSlot, saved });
  const dirty = !matchesSaved(draft, saved);

  function handleUpdate(index: number, patch: Partial<CustomModBlockView>): void {
    setDraft(updateAt(draft, index, patch));
  }

  function handleRemove(index: number): void {
    setDraft(draft.filter((_block, currentIndex) => currentIndex !== index));
  }

  function handleAdd(): void {
    const title = `Block ${draft.length + 1}`;
    const key = Math.max(0, ...draft.map((block) => block.key)) + 1;
    setDraft([...draft, { enabled: true, key, text: "", title }]);
  }

  return (
    <fieldset className="config-group custom-mods">
      <legend>Custom modifiers</legend>
      {draft.map((block, index) => {
        const label = blockLabelOf(block, index);
        return (
          <div
            key={block.key}
            className="custom-mod-block"
            data-testid={`custom-mod-block-${index}`}
          >
            <div className="form-row">
              <label className="check">
                <input
                  type="checkbox"
                  aria-label={`Enable ${label}`}
                  checked={block.enabled}
                  onChange={(event) => {
                    handleUpdate(index, { enabled: event.target.checked });
                  }}
                />
                Enabled
              </label>
              <input
                type="text"
                aria-label={`Block ${index + 1} title`}
                value={block.title}
                placeholder="Block title"
                onChange={(event) => {
                  handleUpdate(index, { title: event.target.value });
                }}
              />
              <button
                type="button"
                aria-label={`Remove ${label}`}
                onClick={() => {
                  handleRemove(index);
                }}
              >
                Remove block
              </button>
            </div>
            <label>
              Custom modifier lines
              <textarea
                rows={4}
                value={block.text}
                placeholder={"+100 to maximum Life\n50% increased Fire Damage"}
                onChange={(event) => {
                  handleUpdate(index, { text: event.target.value });
                }}
              />
            </label>
          </div>
        );
      })}
      <div className="form-row">
        <button type="button" onClick={handleAdd}>
          Add block
        </button>
        <button
          type="button"
          disabled={!dirty}
          onClick={() => {
            void onApply(toPayload(draft));
          }}
        >
          Apply modifiers
        </button>
        {dirty && (
          <span className="badge warn" role="status">
            Unsaved draft
          </span>
        )}
      </div>
    </fieldset>
  );
}

export { CustomModifiers };
