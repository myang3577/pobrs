// Indexes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Refs and callbacks are mutable types that the rule rejects.

import type { KeyedModBlock as DraftBlock, TabDrafts } from "../../../state/use-tab-drafts";
import { useRef, useState } from "react";
import type { BuildEdits } from "../../../state/edits/use-build-edits";
import type { CustomModBlockView } from "../../../backend/types";

interface LiveCustomModsOptions {
  /** Saved custom modifier blocks of the active config set. */
  readonly saved: readonly CustomModBlockView[];
  /** Keeps in-flight edits across tab switches until the backend confirms them. */
  readonly slot: TabDrafts["customMods"];
  /** Build generation and active config set. A draft of another scope is stale. */
  readonly scope: string;
  readonly onSave: BuildEdits["handleSaveCustomModBlocks"];
}

interface LiveCustomMods {
  readonly blocks: readonly DraftBlock[];
  readonly handleAddGroup: () => void;
  readonly handleRemoveGroup: (index: number) => void;
  readonly handleUpdateGroup: (index: number, patch: Partial<CustomModBlockView>) => void;
  readonly handleAppendMod: (index: number, modText: string) => void;
}

function defaultBlock(key: number): DraftBlock {
  return { enabled: true, key, text: "", title: "Default" };
}

function initialBlocks(saved: readonly CustomModBlockView[]): readonly DraftBlock[] {
  if (saved.length === 0) {
    return [defaultBlock(0)];
  }
  return saved.map((block, index) => ({
    enabled: block.enabled,
    key: index,
    text: block.text,
    title: block.title,
  }));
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

function syncKeys(
  current: readonly DraftBlock[],
  saved: readonly CustomModBlockView[],
): readonly DraftBlock[] {
  const next = initialBlocks(saved);
  return next.map((block, index) => ({
    enabled: block.enabled,
    key: current[index]?.key ?? next.length + index,
    text: block.text,
    title: block.title,
  }));
}

function nextKeyOf(blocks: readonly DraftBlock[]): number {
  return Math.max(0, ...blocks.map((block) => block.key)) + 1;
}

function appendModLine(current: string, modText: string): string {
  if (current.length > 0 && !current.endsWith("\n")) {
    return `${current}\n${modText}`;
  }
  return `${current}${modText}`;
}

function patchBlock(block: DraftBlock, patch: Partial<CustomModBlockView>): DraftBlock {
  return {
    enabled: patch.enabled ?? block.enabled,
    key: block.key,
    text: patch.text ?? block.text,
    title: patch.title ?? block.title,
  };
}

function replaceAt(
  blocks: readonly DraftBlock[],
  index: number,
  change: (block: DraftBlock) => DraftBlock,
): readonly DraftBlock[] {
  return blocks.map((block, currentIndex) => {
    if (currentIndex === index) {
      return change(block);
    }
    return block;
  });
}

function removeAt(blocks: readonly DraftBlock[], index: number): readonly DraftBlock[] {
  const remaining = blocks.filter((_block, currentIndex) => currentIndex !== index);
  if (remaining.length === 0) {
    return [defaultBlock(nextKeyOf(blocks))];
  }
  return remaining;
}

function shouldClearSlot(
  stored: boolean,
  current: readonly DraftBlock[] | undefined,
  sent: readonly CustomModBlockView[],
): boolean {
  return stored && current !== undefined && blocksEqual(toPayload(current), sent);
}

/**
 * Live state for Custom Modifiers. Every edit applies to the build immediately while coalescing
 * rapid edits that occur while a save is in flight (matching `useLiveNotes`).
 */
function useLiveCustomMods({ saved, slot, scope, onSave }: LiveCustomModsOptions): LiveCustomMods {
  const [blocks, setBlocks] = useState<readonly DraftBlock[]>(
    () => slot.read(scope) ?? initialBlocks(saved),
  );
  const [seen, setSeen] = useState(saved);
  const waitingRef = useRef(false);

  if (!blocksEqual(seen, saved)) {
    setSeen(saved);
    if (!slot.has(scope)) {
      setBlocks((current) => syncKeys(current, saved));
    }
  }

  async function send(fallback: readonly DraftBlock[]): Promise<void> {
    let sent = toPayload(fallback);
    const stored = await onSave(() => {
      waitingRef.current = false;
      const latest = slot.read(scope);
      sent = toPayload(latest ?? fallback);
      return sent;
    });
    waitingRef.current = false;
    if (shouldClearSlot(stored, slot.read(scope), sent)) {
      slot.clear();
    }
  }

  function commit(next: readonly DraftBlock[]): void {
    setBlocks(next);
    slot.write(scope, next);
    if (!waitingRef.current) {
      waitingRef.current = true;
      void send(next);
    }
  }

  return {
    blocks,
    handleAddGroup: () => {
      const title = `Group ${blocks.length + 1}`;
      commit([...blocks, { enabled: true, key: nextKeyOf(blocks), text: "", title }]);
    },
    handleAppendMod: (index, modText) => {
      commit(
        replaceAt(blocks, index, (block) =>
          patchBlock(block, { text: appendModLine(block.text, modText) }),
        ),
      );
    },
    handleRemoveGroup: (index) => {
      commit(removeAt(blocks, index));
    },
    handleUpdateGroup: (index, patch) => {
      commit(replaceAt(blocks, index, (block) => patchBlock(block, patch)));
    },
  };
}

export { toPayload, useLiveCustomMods };
