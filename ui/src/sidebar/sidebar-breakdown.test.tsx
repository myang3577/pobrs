// Stat fixture values and timer steps read clearer as numeric literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, and events are mutable types that the rule rejects.

import type { BreakdownEntry, BuildView, StatBreakdown } from "../backend/types";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { HOVER_DELAY_MS } from "./use-sidebar-breakdown";
import type { Mock } from "vitest";
import { Sidebar } from "./Sidebar";
import { demoBuild } from "../backend/mock-demo";
import { summarizeBreakdown } from "./breakdown-summary";

type GetBreakdown = (stat: string) => Promise<StatBreakdown | undefined>;

function entry(modType: BreakdownEntry["mod_type"], value: number, source: string): BreakdownEntry {
  return { mod_name: "Life", mod_type: modType, primary: true, source, value };
}

const LIFE_BREAKDOWN: StatBreakdown = {
  base_total: 300,
  entries: [
    entry("BASE", 38, "Base: Level"),
    entry("BASE", 120, "Item: Doom Crown"),
    entry("BASE", 90, "Tree: Heart of Oak"),
    entry("BASE", 52, "Strength"),
    entry("INC", 40, "Tree: Constitution"),
    entry("INC", 12, "Item: Belt"),
    entry("MORE", 10, "Skill: Petrified Blood"),
    entry("INC", 8, "Tree: Small Life"),
  ],
  final_value: 504,
  inc_total: 60,
  more_mult: 1.05,
  override_value: null,
  post_scaling_total: 0,
  stat_key: "Life",
};

const BUILD: BuildView = { ...demoBuild("poe1", true), stats: { Life: 504 } };

interface SidebarSetup {
  readonly getStatBreakdown: Mock<GetBreakdown>;
  readonly onInspectStat: Mock<(stat: string) => void>;
  readonly rerender: (revision: number, build?: BuildView) => void;
}

function renderSidebar(result?: StatBreakdown): SidebarSetup {
  const getStatBreakdown = vi.fn<GetBreakdown>().mockResolvedValue(result);
  const onInspectStat = vi.fn<(stat: string) => void>();
  function element(revision: number, build: BuildView = BUILD): React.JSX.Element {
    return (
      <Sidebar
        game="poe1"
        build={build}
        onInspectStat={onInspectStat}
        getStatBreakdown={getStatBreakdown}
        buildRevision={revision}
      />
    );
  }
  const { rerender } = render(element(1));
  return {
    getStatBreakdown,
    onInspectStat,
    rerender: (revision, build) => {
      rerender(element(revision, build));
    },
  };
}

function lifeButton(): HTMLElement {
  const sidebar = screen.getByRole("complementary", { name: "Build stats" });
  return within(sidebar).getByRole("button", { name: "Total Life" });
}

async function settle(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("sidebar breakdown popover", () => {
  it("loads the hovered stat breakdown after the hover delay", async () => {
    const { getStatBreakdown } = renderSidebar(LIFE_BREAKDOWN);
    fireEvent.mouseOver(lifeButton());
    await settle(HOVER_DELAY_MS - 20);
    expect(getStatBreakdown).not.toHaveBeenCalled();
    await settle(20);
    expect(getStatBreakdown).toHaveBeenCalledWith("Life");
    const popover = screen.getByRole("tooltip", { name: "Life breakdown summary" });
    expect(popover.textContent).toContain("Base 300 · Inc +60% · More ×1.05");
  });

  it("shows the cached breakdown again at once and asks again after a build change", async () => {
    const { getStatBreakdown, rerender } = renderSidebar(LIFE_BREAKDOWN);
    fireEvent.mouseOver(lifeButton());
    await settle(HOVER_DELAY_MS);
    fireEvent.mouseLeave(screen.getByRole("complementary", { name: "Build stats" }));
    expect(screen.queryByRole("tooltip")).toBeNull();
    fireEvent.mouseOver(lifeButton());
    expect(screen.getByRole("tooltip")).toBeDefined();
    rerender(2);
    await settle(HOVER_DELAY_MS);
    expect(getStatBreakdown).toHaveBeenCalledTimes(2);
  });

  it("drops a hover that ends before the delay and ignores a missing breakdown", async () => {
    const { getStatBreakdown } = renderSidebar();
    fireEvent.mouseOver(lifeButton());
    fireEvent.mouseLeave(screen.getByRole("complementary", { name: "Build stats" }));
    await settle(HOVER_DELAY_MS);
    expect(getStatBreakdown).not.toHaveBeenCalled();
    fireEvent.focus(lifeButton());
    await settle(HOVER_DELAY_MS);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("keeps the click that opens the full breakdown in Calcs", async () => {
    const { onInspectStat } = renderSidebar(LIFE_BREAKDOWN);
    fireEvent.focus(lifeButton());
    await settle(HOVER_DELAY_MS);
    fireEvent.click(lifeButton());
    expect(onInspectStat).toHaveBeenCalledWith("Life");
    expect(screen.getByRole("tooltip").className).toBe("sidebar-breakdown-popover");
  });

  it("dismisses the popover on sidebar scroll", async () => {
    renderSidebar(LIFE_BREAKDOWN);
    const sidebar = screen.getByRole("complementary", { name: "Build stats" });
    fireEvent.mouseOver(lifeButton());
    await settle(HOVER_DELAY_MS);
    expect(screen.getByRole("tooltip")).toBeDefined();
    fireEvent.scroll(sidebar);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("dismisses the popover on window blur", async () => {
    renderSidebar(LIFE_BREAKDOWN);
    fireEvent.mouseOver(lifeButton());
    await settle(HOVER_DELAY_MS);
    expect(screen.getByRole("tooltip")).toBeDefined();
    act(() => {
      globalThis.dispatchEvent(new Event("blur"));
    });
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("clears hover without refetching when the hovered stat row unmounts on build change", async () => {
    const { getStatBreakdown, rerender } = renderSidebar(LIFE_BREAKDOWN);
    fireEvent.mouseOver(lifeButton());
    await settle(HOVER_DELAY_MS);
    expect(getStatBreakdown.mock.calls).toStrictEqual([["Life"]]);
    rerender(2, { ...BUILD, evaluated: false, stats: {} });
    await settle(HOVER_DELAY_MS);
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(getStatBreakdown.mock.calls).toStrictEqual([["Life"]]);
  });

  it("clamps the popover left coordinate inside narrow viewports", async () => {
    const originalWidth = globalThis.innerWidth;
    Object.defineProperty(globalThis, "innerWidth", { configurable: true, value: 400 });
    try {
      renderSidebar(LIFE_BREAKDOWN);
      const sidebar = screen.getByRole("complementary", { name: "Build stats" });
      vi.spyOn(sidebar, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 280, 600));
      fireEvent.mouseOver(lifeButton());
      await settle(HOVER_DELAY_MS);
      expect(screen.getByRole("tooltip").style.left).toBe("92px");
    } finally {
      Object.defineProperty(globalThis, "innerWidth", { configurable: true, value: originalWidth });
    }
  });
});

describe(summarizeBreakdown, () => {
  it("caps the contributors and takes the top entries of each type in turns", () => {
    const summary = summarizeBreakdown("Life", LIFE_BREAKDOWN);
    expect(summary.lines.map((line) => line.label)).toStrictEqual([
      "Base · Item: Doom Crown",
      "Base · Tree: Heart of Oak",
      "Base · Strength",
      "Inc · Tree: Constitution",
      "Inc · Item: Belt",
      "More · Skill: Petrified Blood",
    ]);
    expect(summary.lines.map((line) => line.value).slice(0, 3)).toStrictEqual([
      "+120",
      "+90",
      "+52",
    ]);
    expect(summary.hiddenCount).toBe(2);
    expect([summary.title, summary.total]).toStrictEqual(["Life", "504"]);
  });

  it("shows the override and the components of a composite formula", () => {
    const summary = summarizeBreakdown("TotalEHP", {
      ...LIFE_BREAKDOWN,
      components: [{ label: "Life pool", unit: "number", value: 5000 }],
      entries: [],
      override_value: 1,
    });
    expect(summary.formula).toBe("Override 1");
    expect(summary.lines).toStrictEqual([
      { key: "component:0:Life pool", label: "Life pool", value: "5,000" },
    ]);
    expect(summary.hiddenCount).toBe(0);
  });
});
