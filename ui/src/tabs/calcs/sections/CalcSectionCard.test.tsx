// Test fixtures and sequential interaction steps read clearer inline.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

// Test helpers pass DOMRect/callback props directly.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  CalcSectionView,
  CalcsInspectView,
  CalcsSkillTarget,
  ViewStateChange,
} from "../../../backend/types";
import { POE1_XML, evaluatedBuild, stubInspection } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { CalcSectionCard } from "./CalcSectionCard";
import { CalcsOverlayProvider } from "./overlays/CalcsOverlayProvider";
import { useCalcsOverlays } from "./overlays/calcs-overlays-context";

const NOOP_CLICK = vi.fn<(cell: string, anchor: HTMLElement) => void>();
const NOOP_HOVER = vi.fn<(cell?: string, anchor?: HTMLElement) => void>();
const CARD_SELECTION = {
  hoveredCell: undefined,
  onClickCell: NOOP_CLICK,
  onHoverCell: NOOP_HOVER,
  pinnedCell: undefined,
};

const MULTI_SUB_SECTION: CalcSectionView = {
  group: 2,
  id: "Charges",
  sub_sections: [
    {
      col_width: null,
      collapsed: false,
      extra: [],
      id: "Charges",
      label: "Charges",
      rows: [],
    },
    {
      col_width: 96,
      collapsed: false,
      extra: [],
      id: "Endurance",
      label: "Endurance",
      rows: [
        {
          cells: [{ id: "EnduranceCharges", text: [{ color: null, text: "3" }] }],
          color: null,
          label: "Endurance Charges",
        },
      ],
    },
    {
      col_width: null,
      collapsed: false,
      extra: [],
      id: "Frenzy",
      label: "Frenzy",
      rows: [],
    },
  ],
  width: 1,
};

describe(CalcSectionCard, () => {
  it("keeps rowless parent and empty secondary headers, and toggles secondary vs primary collapse", () => {
    const onCollapse = vi.fn<(id: string, subsection: string, collapsed: boolean) => void>();
    render(
      <CalcSectionCard
        section={MULTI_SUB_SECTION}
        selection={CARD_SELECTION}
        onCollapse={onCollapse}
      />,
    );

    expect([
      screen.getByRole("region", { name: "Charges" }).tagName,
      screen.getByRole("region", { name: "Endurance" }).tagName,
      screen.getByRole("region", { name: "Frenzy" }).tagName,
      screen.getByText("Endurance Charges:").textContent,
    ]).toStrictEqual(["SECTION", "SECTION", "SECTION", "Endurance Charges:"]);

    // Secondary toggle hides only Endurance rows; Frenzy header remains visible.
    fireEvent.click(screen.getByRole("button", { name: "Collapse Endurance" }));
    expect([
      screen.queryByText("Endurance Charges:"),
      screen.getByRole("region", { name: "Frenzy" }).tagName,
    ]).toStrictEqual([null, "SECTION"]);

    // Primary toggle collapses the entire section card including secondary headers.
    fireEvent.click(screen.getByRole("button", { name: "Collapse Charges" }));
    expect([
      screen.queryByRole("region", { name: "Endurance" }),
      screen.queryByRole("region", { name: "Frenzy" }),
    ]).toStrictEqual([null, null]);
    expect(onCollapse.mock.calls).toStrictEqual([
      ["Charges", "Endurance", true],
      ["Charges", "Charges", true],
    ]);
  });

  it("applies col_width to value columns and skips search highlighting inside overlays", () => {
    const { container, rerender } = render(
      <CalcSectionCard section={MULTI_SUB_SECTION} selection={CARD_SELECTION} search="endurance" />,
    );

    const cols = container.querySelectorAll("col");
    expect(cols[1]?.getAttribute("style")).toContain("width: 96px");
    expect(container.querySelectorAll('[data-search-match="true"]')).toHaveLength(2);

    rerender(
      <CalcSectionCard
        section={MULTI_SUB_SECTION}
        selection={CARD_SELECTION}
        search="endurance"
        isOverlay
      />,
    );
    expect(container.querySelectorAll('[data-search-match="true"]')).toHaveLength(0);
    expect(screen.queryByRole("button", { name: "Pop out Charges" })).toBeNull();
  });
});

function OverlayTrigger({
  section,
  showCard,
  hideWhenPoppedOut = false,
}: {
  readonly section: CalcSectionView;
  readonly showCard: boolean;
  readonly hideWhenPoppedOut?: boolean | undefined;
}): ReturnType<typeof CalcSectionCard> | null {
  const { openOverlay, poppedOutIds } = useCalcsOverlays();
  if (!showCard || (hideWhenPoppedOut && poppedOutIds.has(section.id))) {
    return null;
  }
  return (
    <CalcSectionCard
      section={section}
      selection={CARD_SELECTION}
      onPopOut={(_id, rect) => {
        openOverlay(section, rect, { group_index: 0 });
      }}
    />
  );
}

async function createOverlayFixture(): Promise<{
  readonly build: Awaited<ReturnType<typeof evaluatedBuild>>;
  readonly inspectCalcs: ReturnType<
    typeof vi.fn<(target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>>
  >;
  readonly onSetViewState: ReturnType<typeof vi.fn<(change: ViewStateChange) => void>>;
}> {
  const build = await evaluatedBuild(POE1_XML);
  const onSetViewState = vi.fn<(change: ViewStateChange) => void>();
  const inspectCalcs = vi
    .fn<(target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>>()
    .mockResolvedValue({
      ...stubInspection(build, 100),
      sections: [MULTI_SUB_SECTION],
    });
  return { build, inspectCalcs, onSetViewState };
}

describe(CalcsOverlayProvider, () => {
  it("pops out a section into a floating overlay that persists when Calcs unmounts and closes via x", async () => {
    const { build, inspectCalcs, onSetViewState } = await createOverlayFixture();
    const { rerender } = render(
      <CalcsOverlayProvider
        build={build}
        buildGeneration={1}
        buildRevision={1}
        inspectCalcs={inspectCalcs}
        onSetViewState={onSetViewState}
        tree={undefined}
      >
        <OverlayTrigger section={MULTI_SUB_SECTION} showCard />
      </CalcsOverlayProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: "Pop out Charges" }));
    const overlay = screen.getByRole("dialog", { name: "Charges overlay" });
    expect(within(overlay).getByText("Endurance Charges:")).toBeInstanceOf(HTMLElement);

    // Switching away from Calcs unmounts the grid card, but the floating overlay stays mounted.
    rerender(
      <CalcsOverlayProvider
        build={build}
        buildGeneration={1}
        buildRevision={1}
        inspectCalcs={inspectCalcs}
        onSetViewState={onSetViewState}
        tree={undefined}
      >
        <OverlayTrigger section={MULTI_SUB_SECTION} showCard={false} />
      </CalcsOverlayProvider>,
    );
    expect(screen.getByRole("dialog", { name: "Charges overlay" })).toBeInstanceOf(HTMLElement);

    fireEvent.click(screen.getByRole("button", { name: "Close Charges overlay" }));
    expect(screen.queryByRole("dialog", { name: "Charges overlay" })).toBeNull();
  });

  it("preserves subsection collapse state across pop-out and close", async () => {
    const { build, inspectCalcs, onSetViewState } = await createOverlayFixture();
    render(
      <CalcsOverlayProvider
        build={build}
        buildGeneration={1}
        buildRevision={1}
        inspectCalcs={inspectCalcs}
        onSetViewState={onSetViewState}
        tree={undefined}
      >
        <OverlayTrigger section={MULTI_SUB_SECTION} showCard hideWhenPoppedOut />
      </CalcsOverlayProvider>,
    );

    // Collapse Endurance on grid card, then pop out: overlay must show Endurance collapsed.
    fireEvent.click(screen.getByRole("button", { name: "Collapse Endurance" }));
    expect(screen.queryByText("Endurance Charges:")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Pop out Charges" }));
    const overlay = screen.getByRole("dialog", { name: "Charges overlay" });
    expect(within(overlay).queryByText("Endurance Charges:")).toBeNull();

    // Expand Endurance inside overlay, then close: grid card must show Endurance expanded.
    fireEvent.click(within(overlay).getByRole("button", { name: "Expand Endurance" }));
    expect(within(overlay).getByText("Endurance Charges:")).toBeInstanceOf(HTMLElement);
    fireEvent.click(within(overlay).getByRole("button", { name: "Close Charges overlay" }));
    expect(screen.getByText("Endurance Charges:")).toBeInstanceOf(HTMLElement);
  });
});
