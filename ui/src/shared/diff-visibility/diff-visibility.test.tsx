// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// The tests render the popup and the previews in small local components.
/* oxlint-disable react/no-multi-comp */

import type { NodeDiffPreview, TreeNodeView } from "../../backend/types";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ItemCard } from "../../tabs/items/card/ItemCard";
import { ItemDiffBadges } from "../../tabs/items/pool/ItemDiffBadges";
import type { JSX } from "react";
import { MasterySelector } from "../../tree/overlay/MasterySelector";
import { TestDiffVisibility } from "../../testing/fixtures/diff-visibility";
import { TreeTooltip } from "../../tree/overlay/tooltip/TreeTooltip";

const DELTAS = [
  { after: 110, before: 100, delta: 10, improved: true, line: "+10 Life", stat: "Life" },
] as const;

const NODE: TreeNodeView = {
  ascendancy: false,
  ascendancy_name: null,
  granted_skills: [],
  id: 2,
  kind: "notable",
  mastery_effects: [{ id: 7, stats: ["+20 to maximum Life"], unsupported_lines: [] }],
  name: "Heavy Buffer",
  stats: ["+10 to Strength"],
  unsupported_lines: [],
  x: 0,
  y: 0,
};

const NODE_PREVIEW: NodeDiffPreview = {
  allocated: true,
  deltas: DELTAS,
  node_id: 2,
  removed_nodes: [],
};

const ITEM_DIFFS = [{ deltas: DELTAS, heading: "Equip in Ring 1" }];
const CONTAINER = { height: 600, width: 800 };
const HOVER = { node: NODE, point: { x: 10, y: 10 } };
const RING_RAW = "Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength";
const PREVIEW_SETTLE_MS = 200;
const NO_TAKEN_EFFECTS: readonly number[] = [];

afterEach(() => {
  vi.useRealTimers();
});

function noop(): void {
  // The tests do not select or close anything.
}

type PreviewEffect = (nodeId: number, effectId: number) => Promise<NodeDiffPreview>;

/** The mastery popup in a diff visibility provider that keeps its state while the popup opens. */
function MasteryPopup({
  open,
  previewEffect,
}: {
  readonly open: boolean;
  readonly previewEffect: PreviewEffect;
}): JSX.Element {
  return (
    <TestDiffVisibility>
      {open && (
        <MasterySelector
          node={NODE}
          allocated
          activeEffectId={undefined}
          previewEffect={previewEffect}
          onSelectEffect={noop}
          takenEffectIds={NO_TAKEN_EFFECTS}
          onClose={noop}
        />
      )}
    </TestDiffVisibility>
  );
}

function Previews(): JSX.Element {
  return (
    <TestDiffVisibility>
      <input aria-label="Notes" />
      <ItemDiffBadges diffs={ITEM_DIFFS} />
      <TreeTooltip containerSize={CONTAINER} hover={HOVER} pathLength={1} preview={NODE_PREVIEW} />
    </TestDiffVisibility>
  );
}

function itemDiff(): HTMLElement | null {
  return screen.queryByLabelText("Item stat diff preview");
}

function treeDiff(): HTMLElement | null {
  return screen.queryByText("Allocating this node will give you:");
}

describe("ctrl+D diff visibility", () => {
  it("shows item and passive tree diffs by default", () => {
    render(<Previews />);
    expect(itemDiff()).not.toBeNull();
    expect(treeDiff()).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Diffs hidden (Ctrl+D)" })).toBeNull();
  });

  it("hides item and passive tree diffs on Ctrl+D and shows them on Cmd+D", () => {
    render(<Previews />);
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });
    expect(itemDiff()).toBeNull();
    expect(treeDiff()).toBeNull();
    expect(screen.getByText("1 points to node")).toBeDefined();
    fireEvent.keyDown(document.body, { key: "D", metaKey: true });
    expect(itemDiff()).not.toBeNull();
  });

  it("prevents the browser default only for the handled shortcut", () => {
    render(<Previews />);
    expect(fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" })).toBe(false);
    expect(fireEvent.keyDown(document.body, { ctrlKey: true, key: "d", shiftKey: true })).toBe(
      true,
    );
    expect(fireEvent.keyDown(document.body, { key: "d" })).toBe(true);
  });

  it("leaves Ctrl+D to text fields and open dialogs", () => {
    render(<Previews />);
    fireEvent.keyDown(screen.getByLabelText("Notes"), { ctrlKey: true, key: "d" });
    expect(itemDiff()).not.toBeNull();
    render(<div role="dialog" aria-label="Modal" />);
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });
    expect(itemDiff()).not.toBeNull();
  });

  it("shows a status chip while diffs are hidden that shows them again on click", () => {
    render(<Previews />);
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });
    fireEvent.click(screen.getByRole("button", { name: "Diffs hidden (Ctrl+D)" }));
    expect(itemDiff()).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Diffs hidden (Ctrl+D)" })).toBeNull();
  });

  it("shows the mastery effect hover diff while diffs show", async () => {
    const previewEffect = vi.fn<PreviewEffect>().mockResolvedValue(NODE_PREVIEW);
    const { container } = render(<MasteryPopup open previewEffect={previewEffect} />);
    fireEvent.mouseEnter(screen.getByRole("button", { name: "+20 to maximum Life" }));
    await vi.waitFor(() => {
      expect(container.querySelector(".mastery-option-preview")).not.toBeNull();
    });
  });

  it("removes the ItemCard diff block and leaves no empty container when Ctrl+D hides diffs", () => {
    const { container } = render(
      <TestDiffVisibility>
        <ItemCard raw={RING_RAW} diffs={ITEM_DIFFS} />
      </TestDiffVisibility>,
    );
    const blocksBefore = container.querySelectorAll(".item-card-block").length;
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });
    const blocksAfter = [...container.querySelectorAll(".item-card-block")];
    expect(blocksAfter.length).toBeLessThan(blocksBefore);
    expect(blocksAfter.every((block) => block.textContent.trim() !== "")).toBe(true);
    expect(itemDiff()).toBeNull();
  });

  it("skips mastery preview IPC requests while diffs are hidden", async () => {
    vi.useFakeTimers();
    const previewMastery = vi.fn<PreviewEffect>().mockResolvedValue(NODE_PREVIEW);
    // Like upstream, the popup takes the keys, so the user hides the diffs before it opens.
    const { container, rerender } = render(
      <MasteryPopup open={false} previewEffect={previewMastery} />,
    );
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });
    rerender(<MasteryPopup open previewEffect={previewMastery} />);
    fireEvent.mouseEnter(screen.getByRole("button", { name: "+20 to maximum Life" }));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(PREVIEW_SETTLE_MS);
    });
    expect(previewMastery).not.toHaveBeenCalled();
    expect(container.querySelector(".mastery-option-preview")).toBeNull();
  });
});
