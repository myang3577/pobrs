// Null values mirror Rust Option<T> payloads.
/* oxlint-disable unicorn/no-null */

import type { Game, GemView, GroupGemStates } from "../../../../backend/types";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { GemList } from "../GemList";
import { plainGem } from "../../../../testing/fixtures/gems";
import { stubGemSlotSource } from "../../../../testing/test-support";

function headers(): string[] {
  return screen.getAllByRole("columnheader").map((header) => header.textContent);
}

function nameBox(name: string): HTMLElement {
  return screen.getByRole("combobox", { name: `Gem name of ${name}` });
}

function nameCell(name: string): HTMLElement | null {
  return nameBox(name).closest("td");
}

const STATES: GroupGemStates = {
  active_skills: [
    {
      effects: [
        {
          base_level: 20,
          base_quality: 0,
          color: "int",
          gem: 0,
          level: 20,
          name: "Arc",
          quality: 0,
        },
        {
          base_level: 20,
          base_quality: 0,
          color: "int",
          gem: 2,
          level: 20,
          name: "Spell Echo",
          quality: 0,
        },
      ],
      minion: null,
    },
  ],
  gems: [],
};

const ARC: readonly GemView[] = [plainGem("Arc")];
const NO_MATCHES: readonly boolean[] = [];
const LINKED: readonly GemView[] = [
  plainGem("Arc"),
  plainGem("Spark"),
  { ...plainGem("Spell Echo Support"), is_support: true },
];

function renderList(game: Game, gems: readonly GemView[], states?: GroupGemStates): void {
  const edit = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(
    <GemList
      game={game}
      source={stubGemSlotSource(game)}
      groupTitle="Main"
      gems={gems}
      groupIndex={0}
      socketMatches={NO_MATCHES}
      states={states}
      onToggleGem={edit}
      onUpdateGem={edit}
      onRemoveGem={edit}
    />,
  );
}

describe("gem list", () => {
  it("has the upstream column headers, with Corrupt: only in PoE 2", () => {
    renderList("poe1", ARC);
    expect(headers()).toStrictEqual(["Gem name:", "Level:", "Quality:", "Enabled:", "Count:"]);
    cleanup();
    renderList("poe2", ARC);
    expect(headers()).toContain("Corrupt:");
  });

  it("highlights the gems that the hovered gem supports or that support it", () => {
    renderList("poe1", LINKED, STATES);
    fireEvent.mouseEnter(nameBox("Arc"));
    expect(nameCell("Spell Echo Support")?.className).toContain("gem-supporting");
    expect(nameCell("Spark")?.className).not.toContain("gem-supporting");
    expect(nameCell("Arc")?.className).not.toContain("gem-supporting");
    fireEvent.mouseLeave(nameBox("Arc"));
    expect(nameCell("Spell Echo Support")?.className).not.toContain("gem-supporting");
  });
});
