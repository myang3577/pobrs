// Inline objects in props keep the fixtures short.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

// Indexes read clearer as literals.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, GemColor, GemView, StatDelta } from "../../../../backend/types";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { GemRow } from "../GemRow";
import type { Mock } from "vitest";
import type { PreviewSkillEdit } from "../../preview/skill-edit-preview";
import type { ReactNode } from "react";
import { SkillEditPreviewContext } from "../../preview/skill-edit-preview";
import { plainGem } from "../../../../testing/fixtures/gems";
import { readFileSync } from "node:fs";
import { stubGemSlotSource } from "../../../../testing/test-support";

async function ok(): Promise<boolean> {
  await Promise.resolve();
  return true;
}

const LOSS: StatDelta = {
  after: 900,
  before: 1000,
  delta: -100,
  improved: false,
  line: "-100 Hit DPS",
  stat: "TotalDPS",
};

function withPreview(children: ReactNode): ReactNode {
  const load = vi.fn<PreviewSkillEdit>().mockResolvedValue([LOSS]);
  return (
    <SkillEditPreviewContext value={{ load, loadGemLevel: undefined, revision: 1 }}>
      {children}
    </SkillEditPreviewContext>
  );
}

/** Each cell of the first row: the label of its control, or its text. */
function cellSummary(): string[] {
  return screen.getAllByRole("cell").map((cell) => {
    const control = cell.querySelector("[aria-label]");
    return control?.getAttribute("aria-label") ?? cell.textContent;
  });
}

function isDisabled(element: HTMLElement): boolean {
  return element.hasAttribute("disabled");
}

function nameBox(name: string): HTMLElement {
  return screen.getByRole("combobox", { name: `Gem name of ${name}` });
}

function renderGem(gem: GemView, game: Game = "poe2", matchesSocket = false): Mock {
  const onUpdateGem = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(
    withPreview(
      <table>
        <tbody>
          <GemRow
            game={game}
            source={stubGemSlotSource(game)}
            gem={gem}
            groupTitle="Main"
            groupIndex={0}
            gemIndex={1}
            highlighted={false}
            matchesSocket={matchesSocket}
            onHover={vi.fn<() => void>()}
            onHoverEnd={vi.fn<() => void>()}
            onToggleGem={ok}
            onUpdateGem={onUpdateGem}
            onRemoveGem={ok}
          />
        </tbody>
      </table>,
    ),
  );
  return onUpdateGem;
}

describe("gem row", () => {
  it("has the upstream columns, starting with the x that removes the gem", () => {
    renderGem({
      ...plainGem("Spark"),
      corruption: "none",
      enabled: false,
      err_msg: "Unrecognised gem name 'Spark'",
    });
    expect(cellSummary()).toStrictEqual([
      "Remove gem Spark",
      "Gem name of Spark",
      "Level of Spark",
      "Quality of Spark",
      "Enable gem Spark",
      "Count of Spark",
      "Corruption of Spark",
      "Unrecognised gem name 'Spark'",
    ]);
    const remove = screen.getByRole("button", { name: "Remove gem Spark" });
    expect([remove.textContent, remove.title]).toStrictEqual(["x", "Remove this gem."]);
    expect(screen.queryByText(/\(disabled\)/u)).toBeNull();
  });

  it("enables each skill of a Vaal gem on a row below the gem", () => {
    const onUpdateGem = renderGem({
      ...plainGem("Vaal Grace"),
      vaal_skills: [
        { enabled: true, name: "Vaal Grace" },
        { enabled: false, name: "Grace" },
      ],
    });
    const [gemRow, vaalRow] = screen.getAllByRole("row");
    expect(vaalRow?.textContent).toContain("Enable Vaal Grace:");
    expect(gemRow?.textContent).not.toContain("Enable Grace:");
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
    const controls = [
      screen.getByRole("checkbox", { name: "Enable gem Doom Blast" }),
      screen.getByLabelText("Level of Doom Blast"),
      screen.getByLabelText("Quality of Doom Blast"),
      screen.getByRole("button", { name: "Remove gem Doom Blast" }),
      nameBox("Doom Blast"),
    ];
    expect(controls.map((control) => isDisabled(control))).toStrictEqual([
      true,
      true,
      true,
      true,
      true,
    ]);
    expect(screen.queryByLabelText("Count of Doom Blast")).toBeNull();
  });

  it("has no corruption control for a PoE 1 gem", () => {
    renderGem({ ...plainGem("Cleave"), color: "str" }, "poe1");
    expect(screen.queryByText("Corrupt:")).toBeNull();
  });
});

/** The frame width, frame color, and text color of the quality of a Cleave gem. */
function qualityColors(game: Game, color: GemColor, matchesSocket: boolean): string[] {
  renderGem({ ...plainGem("Cleave"), color }, game, matchesSocket);
  const style = getComputedStyle(screen.getByLabelText("Quality of Cleave"));
  return [style.borderTopWidth, style.borderTopColor, style.color];
}

// Vitest does not load CSS imports, so these tests add the style sheets to the document.
describe("gem quality frame", () => {
  const sheets = ["../../../../styles.css", "../../skill-group.css"].map((path) => {
    const style = document.createElement("style");
    style.textContent = readFileSync(new URL(path, import.meta.url), "utf8");
    return style;
  });
  beforeAll(() => {
    document.head.append(...sheets);
  });

  afterAll(() => {
    for (const sheet of sheets) {
      sheet.remove();
    }
  });

  // Only a PoE 1 gem in a socket of its color has a frame of that color. The text keeps its color.
  it.each([
    { color: "str", frame: "rgb(224, 85, 85)", game: "poe1", match: true, width: "1px" },
    { color: "dex", frame: "rgb(85, 204, 102)", game: "poe1", match: true, width: "1px" },
    { color: "int", frame: "rgb(102, 153, 255)", game: "poe1", match: true, width: "1px" },
    { color: "str", frame: "rgb(237, 237, 238)", game: "poe1", match: false, width: "0px" },
    { color: "str", frame: "rgb(237, 237, 238)", game: "poe2", match: true, width: "0px" },
  ] as const)("frames the quality of a $game $color gem (socket match: $match)", (row) => {
    expect(qualityColors(row.game, row.color, row.match)).toStrictEqual([
      row.width,
      row.frame,
      "rgb(237, 237, 238)",
    ]);
  });

  it("shows a focus underline on a socket-matched PoE 1 gem quality input", () => {
    renderGem({ ...plainGem("Cleave"), color: "str" }, "poe1", true);
    const quality = screen.getByLabelText("Quality of Cleave");
    expect(getComputedStyle(quality).boxShadow).toBe("none");
    quality.focus();
    expect(getComputedStyle(quality).boxShadow).toBe("rgb(237, 237, 238) 0px -2px inset");
  });
});

describe("gem row tooltips", () => {
  it("shows the gem tooltip while the pointer is on the closed gem name", () => {
    renderGem(plainGem("Doom Blast"));
    const name = nameBox("Doom Blast");
    fireEvent.mouseEnter(name);
    expect(screen.getByRole("tooltip").textContent).toContain("Doom Blast");
    fireEvent.mouseLeave(name);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("compares the stats of a toggle of the gem", async () => {
    renderGem(plainGem("Spark"));
    fireEvent.mouseEnter(screen.getByRole("checkbox", { name: "Enable gem Spark" }));
    const tooltip = await screen.findByRole("tooltip");
    expect(tooltip.textContent).toContain("Disabling this gem will give you:");
    expect(tooltip.textContent).toContain("-100 Hit DPS");
  });

  it("compares the stats of quality 20", async () => {
    renderGem(plainGem("Spark"));
    fireEvent.mouseEnter(screen.getByLabelText("Quality of Spark"));
    const tooltip = await screen.findByRole("tooltip");
    expect(tooltip.textContent).toContain("Setting to 20 quality will give you:");
  });
});
