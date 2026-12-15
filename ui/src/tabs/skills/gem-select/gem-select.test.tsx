// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Stat changes and indexes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

// Tauri payloads use null for Option::None.

import type {
  GemOption,
  GemRankEntry,
  GemRankingResult,
  GemView,
  RankGemsInput,
  StatDelta,
} from "../../../backend/types";
import type { LoadChosenGemLevel, PreviewSkillEdit } from "../preview/skill-edit-preview";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { GemRanker } from "../ranking/format-rank";
import { GemSelect } from "./GemSelect";
import { NEW_TAB_VISIBILITY } from "../ranking/format-rank";
import { SkillEditPreviewContext } from "../preview/skill-edit-preview";
import { createDeferred } from "../../../testing/test-support";
import { plainGem } from "../../../testing/fixtures/gems";

function option(name: string, tags: readonly string[]): GemOption {
  return {
    can_imbue: false,
    color: "int",
    default_level: 20,
    gem_id: `Gems/${name}`,
    is_exceptional: false,
    is_support: tags.includes("support"),
    level_requirement: 1,
    listing: "listed",
    name,
    skill_id: name,
    tags,
  };
}

const GEMS: readonly GemOption[] = [
  option("Arc", ["grants_active_skill", "spell"]),
  option("Fireball", ["grants_active_skill", "spell"]),
  option("Zealotry", ["aura", "grants_active_skill"]),
  option("Controlled Destruction", ["support"]),
  option("Faster Attacks", ["support"]),
  option("Spell Echo", ["support"]),
];

function entry(name: string, isSupport: boolean, delta: number): GemRankEntry {
  return { delta, gem_id: `Gems/${name}`, is_support: isSupport, name };
}

function ranking(input: RankGemsInput): GemRankingResult {
  return {
    entries: [
      entry("Spell Echo", true, 80),
      entry("Controlled Destruction", true, -5),
      entry("Zealotry", false, 30),
    ],
    gem_index: input.gemIndex,
    group_index: input.groupIndex,
    stat: input.stat,
  };
}

interface Rendered {
  readonly onChoose: ReturnType<typeof vi.fn<(gem: GemOption) => Promise<boolean>>>;
  readonly onRemove: ReturnType<typeof vi.fn<() => void>>;
  readonly rank: ReturnType<typeof vi.fn<(input: RankGemsInput) => Promise<GemRankingResult>>>;
  readonly box: HTMLElement;
}

interface RenderOptions {
  readonly gem?: GemView | undefined;
  readonly rank?: ((input: RankGemsInput) => Promise<GemRankingResult>) | undefined;
  readonly preview?: PreviewSkillEdit | undefined;
}

async function rankNow(input: RankGemsInput): Promise<GemRankingResult> {
  await Promise.resolve();
  return ranking(input);
}

/** The label and the gem slot of the box: the slot after the last gem, or the slot of Arc. */
function slotOf(gem: GemView | undefined): readonly [string, number] {
  if (gem === undefined) {
    return ["Gem name for Main", 1];
  }
  return ["Gem name of Arc", 0];
}

function renderSelect(options: RenderOptions = {}): Rendered {
  const onChoose = vi.fn<(gem: GemOption) => Promise<boolean>>().mockResolvedValue(true);
  const onRemove = vi.fn<() => void>();
  const rank = vi.fn<(input: RankGemsInput) => Promise<GemRankingResult>>(options.rank ?? rankNow);
  const ranker: GemRanker = {
    buildRevision: 1,
    game: "poe1",
    rank,
    visibility: NEW_TAB_VISIBILITY,
  };
  const [label, gemIndex] = slotOf(options.gem);
  const loadGemLevel = vi.fn<LoadChosenGemLevel>().mockResolvedValue(20);
  render(
    <SkillEditPreviewContext value={{ load: options.preview, loadGemLevel, revision: 1 }}>
      <GemSelect
        label={label}
        groupIndex={0}
        gemIndex={gemIndex}
        gem={options.gem}
        gems={{ error: undefined, items: GEMS, status: "ready" }}
        ranker={ranker}
        disabled={false}
        newGroupFocus={false}
        onChoose={onChoose}
        onRemove={onRemove}
        onHover={vi.fn<() => void>()}
        onHoverEnd={vi.fn<() => void>()}
        onNote={undefined}
      />
    </SkillEditPreviewContext>,
  );
  return { box: screen.getByRole("combobox", { name: label }), onChoose, onRemove, rank };
}

function listed(): string[] {
  return screen.getAllByRole("option").map((row) => row.textContent);
}

async function openList(box: HTMLElement): Promise<void> {
  fireEvent.focus(box);
  await screen.findByRole("listbox");
  await vi.waitFor(() => {
    expect(screen.queryByText("Sorting")).toBeNull();
  });
}

describe("gem combobox", () => {
  it("lists every gem with the supports of the group first by their stat change", async () => {
    const { box, rank } = renderSelect();
    await openList(box);
    expect(rank).toHaveBeenCalledExactlyOnceWith({
      gemIndex: 1,
      groupIndex: 0,
      stat: "combined_dps",
    });
    // The active gems stay in the list with Sort gems by DPS on.
    expect(listed()).toStrictEqual([
      "Spell Echo✓",
      "Controlled Destruction✓",
      "Zealotry+",
      "Arc",
      "Faster Attacks",
      "Fireball",
    ]);
    const marks = screen.getAllByRole("option").map((row) => {
      const mark = row.querySelector<HTMLElement>(".gem-select-mark");
      return mark?.dataset["direction"];
    });
    expect(marks).toStrictEqual([
      "positive",
      "negative",
      "positive",
      undefined,
      undefined,
      undefined,
    ]);
  });

  it("shows Sorting until the stat changes load", async () => {
    const pending = createDeferred<GemRankingResult>();
    const { box } = renderSelect({ rank: async () => pending.promise });
    fireEvent.focus(box);
    expect(screen.getByText("Sorting")).toBeDefined();
    expect(listed()[0]).toBe("Arc");
    await act(async () => {
      pending.resolve(ranking({ gemIndex: 1, groupIndex: 0, stat: "combined_dps" }));
      await pending.promise;
    });
    expect(screen.queryByText("Sorting")).toBeNull();
    expect(listed()[0]).toBe("Spell Echo✓");
  });

  it("searches as the user types and chooses the first gem on Enter", async () => {
    const { box, onChoose } = renderSelect();
    await openList(box);
    fireEvent.change(box, { target: { value: "fire" } });
    expect(listed()).toStrictEqual(["Fireball"]);
    fireEvent.keyDown(box, { key: "Enter" });
    expect(onChoose).toHaveBeenCalledExactlyOnceWith(GEMS[1]);
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("selects with the arrow keys and goes back to the search above the first gem", async () => {
    const { box, onChoose } = renderSelect();
    await openList(box);
    // Spell Echo, Controlled Destruction, Zealotry, Faster Attacks, Fireball.
    fireEvent.change(box, { target: { value: "e" } });
    fireEvent.keyDown(box, { key: "ArrowDown" });
    expect(box).toHaveProperty("value", "Spell Echo");
    expect(screen.getByRole("option", { selected: true }).textContent).toBe("Spell Echo✓");
    fireEvent.keyDown(box, { key: "ArrowUp" });
    expect(box).toHaveProperty("value", "e");
    expect(screen.queryByRole("option", { selected: true })).toBeNull();
    fireEvent.keyDown(box, { key: "ArrowDown" });
    fireEvent.keyDown(box, { key: "ArrowDown" });
    fireEvent.keyDown(box, { key: "Enter" });
    expect(onChoose).toHaveBeenCalledExactlyOnceWith(GEMS[3]);
  });

  it("chooses a clicked gem, and keeps the gem of the slot on Escape or a focus loss", async () => {
    const { box, onChoose } = renderSelect({ gem: plainGem("Arc") });
    await openList(box);
    expect(screen.getByRole("option", { selected: true }).textContent).toBe("Arc");
    fireEvent.change(box, { target: { value: "zeal" } });
    fireEvent.keyDown(box, { key: "Escape" });
    expect(box).toHaveProperty("value", "Arc");
    fireEvent.keyDown(box, { key: "Enter" });
    fireEvent.change(box, { target: { value: "zeal" } });
    fireEvent.blur(box);
    expect(box).toHaveProperty("value", "Arc");
    expect(onChoose).not.toHaveBeenCalled();

    await openList(box);
    fireEvent.click(screen.getByRole("option", { name: "Zealotry+" }));
    expect(onChoose).toHaveBeenCalledExactlyOnceWith(GEMS[2]);
  });

  it("does not choose the gem of the slot again", async () => {
    const { box, onChoose } = renderSelect({ gem: plainGem("Arc") });
    await openList(box);
    fireEvent.keyDown(box, { key: "Enter" });
    expect(onChoose).not.toHaveBeenCalled();
  });

  it("removes the gem of the slot on Enter without a match", async () => {
    const { box, onRemove } = renderSelect({ gem: plainGem("Arc") });
    await openList(box);
    fireEvent.change(box, { target: { value: "zzz" } });
    expect(screen.getByText("<No matches>")).toBeDefined();
    fireEvent.keyDown(box, { key: "Enter" });
    expect(onRemove).toHaveBeenCalledExactlyOnceWith();
  });

  it("shows only the active or the support gems after a click on A or S", async () => {
    const { box } = renderSelect();
    fireEvent.mouseDown(screen.getByRole("button", { name: "Only show Support gems" }));
    await screen.findByRole("listbox");
    expect(listed()).toHaveLength(3);
    expect(listed().every((text) => /Echo|Destruction|Faster/u.test(text))).toBe(true);
    fireEvent.blur(box);
    fireEvent.mouseDown(screen.getByRole("button", { name: "Only show Active gems" }));
    expect(listed()).toHaveLength(3);
    expect(listed().every((text) => /Arc|Fireball|Zealotry/u.test(text))).toBe(true);
    fireEvent.blur(box);
    fireEvent.mouseDown(box);
    fireEvent.focus(box);
    expect(listed()).toHaveLength(GEMS.length);
  });

  it("compares the stats of choosing the hovered gem", async () => {
    const delta: StatDelta = {
      after: 180,
      before: 100,
      delta: 80,
      improved: true,
      line: "+80 Hit DPS",
      stat: "TotalDPS",
    };
    const preview = vi.fn<PreviewSkillEdit>().mockResolvedValue([delta]);
    const { box } = renderSelect({ preview });
    await openList(box);
    fireEvent.mouseEnter(screen.getByRole("option", { name: "Spell Echo✓" }));
    const tooltip = await screen.findByRole("tooltip");
    await within(tooltip).findByText("Selecting this gem will give you:");
    expect(tooltip.textContent).toContain("+80 Hit DPS");
    expect(preview).toHaveBeenCalledWith({
      gem_id: "Gems/Spell Echo",
      gem_index: 1,
      group_index: 0,
      kind: "choose_gem",
    });
  });

  it("shows the search hint on the empty slot", () => {
    const { box } = renderSelect();
    fireEvent.mouseEnter(box);
    expect(screen.getByRole("tooltip").textContent).toContain("Prefix tag searches with a colon");
  });
});
