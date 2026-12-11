// Inline objects in props keep the fixtures short.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

// Null values mirror Rust Option<T> payloads.
/* oxlint-disable unicorn/no-null */

import type { GemOption, GemView, SkillGroupView } from "../../../backend/types";
import { POE1_XML, evaluatedBuild, stubRanker } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { GameList } from "../../use-game-list";
import { GemRow } from "./GemRow";
import type { Mock } from "vitest";
import { SkillGroupCard } from "../SkillGroupCard";
import { plainGem } from "../../../testing/fixtures/gems";

async function ok(): Promise<boolean> {
  await Promise.resolve();
  return true;
}

const ORDER = { count: 2, onDuplicate: ok, onMove: ok };
const NO_GEMS: GameList<GemOption> = { error: undefined, items: [], status: "ready" };

function renderGem(gem: GemView): Mock {
  const onUpdateGem = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(
    <GemRow
      game="poe2"
      gem={gem}
      groupIndex={0}
      gemIndex={1}
      onToggleGem={ok}
      onUpdateGem={onUpdateGem}
      onSetGemSkillPart={ok}
      onRemoveGem={ok}
    />,
  );
  return onUpdateGem;
}

describe("gem row", () => {
  it("enables each skill of a Vaal gem", () => {
    const onUpdateGem = renderGem({
      ...plainGem("Vaal Grace"),
      vaal_skills: [
        { enabled: true, name: "Vaal Grace" },
        { enabled: false, name: "Grace" },
      ],
    });
    fireEvent.click(screen.getByRole("checkbox", { name: "Enable Vaal Grace" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "Enable Grace" }));
    expect(onUpdateGem.mock.calls).toStrictEqual([
      [{ enableGlobal1: false, gemIndex: 1, groupIndex: 0 }],
      [{ enableGlobal2: true, gemIndex: 1, groupIndex: 0 }],
    ]);
  });

  it("sets the corruption of a gem that can have one", () => {
    const onUpdateGem = renderGem({ ...plainGem("Spark"), corruption: "corrupted" });
    const select = screen.getByLabelText<HTMLSelectElement>("Corruption of Spark");
    expect(select.value).toBe("corrupted");
    fireEvent.change(select, { target: { value: "level_up" } });
    expect(onUpdateGem).toHaveBeenCalledWith({
      corruption: "level_up",
      gemIndex: 1,
      groupIndex: 0,
    });
  });

  it("does not let the user change a gem that an item grants", () => {
    renderGem({ ...plainGem("Doom Blast"), is_granted: true });
    expect(screen.getByRole("checkbox", { name: "Enable gem Doom Blast" })).toHaveProperty(
      "disabled",
      true,
    );
    expect(screen.queryByLabelText("Level of Doom Blast")).toBeNull();
    expect(screen.queryByLabelText("Count of Doom Blast")).toBeNull();
    expect(screen.queryByRole("button", { name: "Remove gem Doom Blast" })).toBeNull();
  });
});

describe("gem preview", () => {
  it.each([
    ["checkbox", "Enable gem Doom Blast", false],
    ["button", "Doom Blast", true],
  ])("opens with keyboard focus on the %s", (role, name, isGranted) => {
    renderGem({ ...plainGem("Doom Blast"), is_granted: isGranted });
    const target = screen.getByRole(role, { name });
    expect(target).toHaveProperty("disabled", false);
    fireEvent.focus(target);
    expect(screen.getByRole("tooltip").textContent).toContain("Doom Blast");
    fireEvent.blur(target);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});

async function renderGroup(
  game: "poe1" | "poe2",
  grantedBy: SkillGroupView["granted_by"],
): Promise<void> {
  const build = await evaluatedBuild(POE1_XML);
  const [main] = build.skills;
  if (main === undefined) {
    throw new Error("the demo build has no skill group");
  }
  const group = { ...main, granted_by: grantedBy, label: "Doom", source: "Item:4:Doom Crown" };
  render(
    <SkillGroupCard
      group={group}
      groupIndex={0}
      game={game}
      gems={NO_GEMS}
      order={ORDER}
      ranker={stubRanker(game)}
      slotImbuedElsewhere={false}
      onToggleGroup={ok}
      onToggleGem={ok}
      onSetFullDps={ok}
      onSetImbuedSupport={ok}
      onRemoveGroup={ok}
      onUpdateGroup={ok}
      onAddGem={ok}
      onRemoveGem={ok}
      onUpdateGem={ok}
      onSetGemSkillPart={ok}
    />,
  );
}

const DELETE = { name: "Delete skill group Doom" };

describe("skill group of an item", () => {
  it("shows its source and cannot be deleted or copied while the build uses the item", async () => {
    await renderGroup("poe1", { in_use: true, name: "Doom Crown" });
    expect(screen.getByText(/Source: Doom Crown\./u).textContent).toContain("un-equip the item");
    expect(screen.queryByRole("button", DELETE)).toBeNull();
    expect(screen.queryByRole("button", { name: "Duplicate skill group Doom" })).toBeNull();
    expect(screen.queryByLabelText("Gem name for Doom")).toBeNull();
  });

  it("can be deleted when the build does not use the item any more", async () => {
    await renderGroup("poe1", { in_use: false, name: "Doom Crown" });
    expect(screen.getByRole("button", DELETE)).toBeDefined();
  });

  it("takes support gems in PoE 2", async () => {
    await renderGroup("poe2", { in_use: true, name: "Doom Crown" });
    expect(screen.getByLabelText("Gem name for Doom")).toBeDefined();
  });

  it("is like any other group for a group of the user", async () => {
    await renderGroup("poe1", null);
    expect(screen.queryByText(/Source:/u)).toBeNull();
    expect(screen.getByRole("button", DELETE)).toBeDefined();
  });
});
