// Stat fixture values and timer steps read clearer as numeric literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { BuildView, CellBreakdown, IpcClient } from "../backend/types";
import type { SidebarRow, SidebarView } from "../backend/types/calcs";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { HOVER_DELAY_MS } from "./use-sidebar-breakdown";
import type { Mock } from "vitest";
import { Sidebar } from "./Sidebar";
import { demoBuild } from "../backend/mock-demo";

type GetBreakdown = IpcClient["getSidebarBreakdown"];

const LIFE_BREAKDOWN: CellBreakdown = {
  label: "Total",
  parts: [
    {
      breakdown: undefined,
      label: "Modifiers",
      mod_table: {
        columns: [
          { label: "Value", right: true },
          { label: "Source", right: false },
          { label: "Source Name", right: false },
        ],
        footer: null,
        label: null,
        rows: [
          [
            { spans: [{ color: null, text: "38" }] },
            { spans: [{ color: null, text: "Tree" }] },
            { spans: [{ color: null, text: "Life Node" }] },
          ],
        ],
      },
      mods: [{ mod_name: "Life", mod_type: "BASE", primary: true, source: "Tree:1", value: 38 }],
    },
  ],
};

function statRow(key: string, statBreakdown: string | null): SidebarRow {
  return {
    breakdown: statBreakdown,
    color: null,
    key,
    label: key,
    lower_is_better: false,
    negative: false,
    note: null,
    scale: 1,
    skill_part: null,
    source: null,
    text: "504",
  };
}

const SIDEBAR: SidebarView = {
  minion: [[statRow("Minion.Life", "Minion.Life")]],
  player: [[statRow("Life", "Life"), statRow("Str", null)]],
  skill_disabled: false,
  warnings: [],
};

const BUILD: BuildView = { ...demoBuild("poe1", true), sidebar: SIDEBAR };

interface SidebarSetup {
  readonly getSidebarBreakdown: Mock<GetBreakdown>;
  readonly rerender: (revision: number, build?: BuildView) => void;
}

function renderSidebar(result?: CellBreakdown): SidebarSetup {
  const getSidebarBreakdown = vi.fn<GetBreakdown>().mockResolvedValue(result);
  function element(revision: number, build: BuildView = BUILD): React.JSX.Element {
    return (
      <Sidebar
        game="poe1"
        build={build}
        getSidebarBreakdown={getSidebarBreakdown}
        buildRevision={revision}
      />
    );
  }
  const { rerender } = render(element(1));
  return {
    getSidebarBreakdown,
    rerender: (revision, build) => {
      rerender(element(revision, build));
    },
  };
}

async function settle(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

function sidebar(): HTMLElement {
  return screen.getByRole("complementary", { name: "Build stats" });
}

function row(key: string): HTMLElement {
  const found = sidebar().querySelector<HTMLElement>(`.stat-row[data-stat="${key}"]`);
  if (found === null) {
    throw new Error(`no row ${key}`);
  }
  return found;
}

function breakdown(): HTMLElement | null {
  return screen.queryByRole("region", { name: "Total breakdown" });
}

function shownBreakdown(): HTMLElement {
  return screen.getByRole("region", { name: "Total breakdown" });
}

/** Hovers a row and waits for the hover delay. */
async function hover(key: string): Promise<void> {
  fireEvent.mouseOver(row(key));
  await settle(HOVER_DELAY_MS);
}

/** Clicks a row and lets its breakdown load. */
async function pin(key: string): Promise<void> {
  fireEvent.click(row(key));
  await settle(0);
}

/** Hovers, focuses, and clicks the value button of `key` to pin its breakdown. */
async function hoverFocusAndPin(key: string): Promise<HTMLElement> {
  const value = within(row(key)).getByRole("button");
  fireEvent.mouseOver(value);
  fireEvent.focus(value);
  fireEvent.click(value);
  await settle(0);
  return value;
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("sidebar breakdown", () => {
  it("loads the breakdown of the hovered row after the hover delay", async () => {
    const { getSidebarBreakdown } = renderSidebar(LIFE_BREAKDOWN);
    // The whole row takes the hover, not only its value.
    fireEvent.mouseOver(within(row("Life")).getByText("Life:"));
    await settle(HOVER_DELAY_MS - 20);
    expect(getSidebarBreakdown).not.toHaveBeenCalled();
    await settle(20);
    expect(getSidebarBreakdown).toHaveBeenCalledWith("Life");
    expect(shownBreakdown().dataset["pinned"]).toBe("false");
    expect(within(shownBreakdown()).getByText("Life Node")).toBeDefined();
  });

  it("does not show a breakdown for a row without one, and asks for that of the minion", async () => {
    const { getSidebarBreakdown } = renderSidebar(LIFE_BREAKDOWN);
    expect(row("Str").dataset["breakdown"]).toBeUndefined();
    expect(row("Str").querySelector("button")).toBeNull();
    await hover("Str");
    expect(getSidebarBreakdown).not.toHaveBeenCalled();
    await hover("Minion.Life");
    expect(getSidebarBreakdown).toHaveBeenCalledWith("Minion.Life");
  });

  it("shows the cached breakdown again at once and asks again after a build change", async () => {
    const { getSidebarBreakdown, rerender } = renderSidebar(LIFE_BREAKDOWN);
    await hover("Life");
    fireEvent.mouseLeave(sidebar());
    expect(breakdown()).toBeNull();
    fireEvent.mouseOver(row("Life"));
    expect(breakdown()).not.toBeNull();
    rerender(2);
    await settle(HOVER_DELAY_MS);
    expect(getSidebarBreakdown).toHaveBeenCalledTimes(2);
  });

  it("drops a hover that ends before the delay and ignores a missing breakdown", async () => {
    const { getSidebarBreakdown } = renderSidebar();
    fireEvent.mouseOver(row("Life"));
    fireEvent.mouseLeave(sidebar());
    await settle(HOVER_DELAY_MS);
    expect(getSidebarBreakdown).not.toHaveBeenCalled();
    fireEvent.focus(within(row("Life")).getByRole("button"));
    await settle(HOVER_DELAY_MS);
    expect(breakdown()).toBeNull();
  });

  it("dismisses a hovered breakdown on sidebar scroll and on window blur", async () => {
    renderSidebar(LIFE_BREAKDOWN);
    await hover("Life");
    fireEvent.scroll(sidebar());
    expect(breakdown()).toBeNull();
    fireEvent.mouseOver(row("Life"));
    expect(breakdown()).not.toBeNull();
    act(() => {
      globalThis.dispatchEvent(new Event("blur"));
    });
    expect(breakdown()).toBeNull();
  });

  it("places the breakdown beside the sidebar, level with the row", async () => {
    renderSidebar(LIFE_BREAKDOWN);
    vi.spyOn(sidebar(), "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 300, 600));
    vi.spyOn(row("Life"), "getBoundingClientRect").mockReturnValue(new DOMRect(0, 120, 300, 16));
    await hover("Life");
    const { style } = shownBreakdown();
    expect([style.left, style.top]).toStrictEqual(["308px", "120px"]);
  });
});

describe("sidebar breakdown pinning", () => {
  it("pins the breakdown on a click of its value", async () => {
    renderSidebar(LIFE_BREAKDOWN);
    const value = within(row("Life")).getByRole("button", { name: "504" });
    fireEvent.click(value);
    await settle(0);
    expect(shownBreakdown().dataset["pinned"]).toBe("true");
    expect(value.getAttribute("aria-pressed")).toBe("true");
  });

  it("keeps a pinned breakdown on hovers and clears it on the next click, as upstream", async () => {
    renderSidebar(LIFE_BREAKDOWN);
    await pin("Life");
    fireEvent.mouseLeave(sidebar());
    await hover("Minion.Life");
    expect(shownBreakdown().dataset["pinned"]).toBe("true");
    fireEvent.click(row("Minion.Life"));
    expect(breakdown()).toBeNull();
  });

  it("clears the pinned breakdown on a click outside it", async () => {
    renderSidebar(LIFE_BREAKDOWN);
    await pin("Life");
    fireEvent.pointerDown(shownBreakdown());
    expect(breakdown()).not.toBeNull();
    fireEvent.pointerDown(document.body);
    expect(breakdown()).toBeNull();
  });

  it("clears the pinned breakdown on Escape even while hovered and focused", async () => {
    renderSidebar(LIFE_BREAKDOWN);
    await hoverFocusAndPin("Life");
    expect(shownBreakdown().dataset["pinned"]).toBe("true");
    fireEvent.keyDown(document, { key: "Escape" });
    expect(breakdown()).toBeNull();
  });

  it("clears the pinned breakdown on a second click while hovered and focused", async () => {
    renderSidebar(LIFE_BREAKDOWN);
    const value = await hoverFocusAndPin("Life");
    expect(shownBreakdown().dataset["pinned"]).toBe("true");
    fireEvent.click(value);
    expect(breakdown()).toBeNull();
  });

  it("clears a pin with an empty breakdown so other rows still hover and pin", async () => {
    const { getSidebarBreakdown } = renderSidebar();
    await pin("Minion.Life");
    expect(breakdown()).toBeNull();
    expect(within(row("Minion.Life")).getByRole("button").getAttribute("aria-pressed")).toBe(
      "false",
    );
    getSidebarBreakdown.mockResolvedValue(LIFE_BREAKDOWN);
    await hover("Life");
    expect(shownBreakdown().dataset["pinned"]).toBe("false");
    await pin("Life");
    expect(shownBreakdown().dataset["pinned"]).toBe("true");
  });

  it("clears a pin whose row unmounts so remaining rows still hover", async () => {
    const { rerender } = renderSidebar(LIFE_BREAKDOWN);
    await pin("Minion.Life");
    expect(shownBreakdown().dataset["pinned"]).toBe("true");
    rerender(2, { ...BUILD, sidebar: { ...SIDEBAR, minion: null } });
    expect(breakdown()).toBeNull();
    await hover("Life");
    expect(shownBreakdown().dataset["pinned"]).toBe("false");
  });
});
