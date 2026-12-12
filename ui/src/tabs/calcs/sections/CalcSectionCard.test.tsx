import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { CalcSectionCard } from "./CalcSectionCard";
import type { CalcSectionView } from "../../../backend/types";
import { VALID_BUILD_VIEW } from "../../../testing/fixtures/build-view";
import { mockCalcSections } from "../../../backend/mock-build/stats";
import { parseBuildView } from "../../../backend/validate/build-view";

type Collapse = (id: string, subsection: string, collapsed: boolean) => void;

/** The first section of a demo build, with its first sub-section collapsed. */
function collapsedSection(): CalcSectionView {
  const [section] = mockCalcSections(parseBuildView(VALID_BUILD_VIEW, "test"), { Life: 4321 });
  if (section === undefined) {
    throw new Error("the demo build has no section");
  }
  const [sub] = section.sub_sections;
  if (sub === undefined) {
    throw new Error("the demo section has no sub-section");
  }
  return { ...section, sub_sections: [{ ...sub, collapsed: true }] };
}

const SELECTION = { onSelectCell: vi.fn<(cell: string) => void>(), selectedCell: undefined };

function renderSection(onCollapse: Collapse): CalcSectionView {
  const section = collapsedSection();
  render(<CalcSectionCard section={section} selection={SELECTION} onCollapse={onCollapse} />);
  return section;
}

/** Opens or closes the sub-section as a click on its header does. */
function toggle(open: boolean): void {
  const details = screen.getByRole<HTMLDetailsElement>("group");
  details.open = open;
  fireEvent(details, new Event("toggle"));
}

describe("a section of the Calcs tab", () => {
  it("shows the saved collapsed state of a sub-section", () => {
    renderSection(vi.fn<Collapse>());
    expect(screen.getByRole<HTMLDetailsElement>("group").open).toBe(false);
  });

  it("keeps the collapsed state of a sub-section that the user toggles", () => {
    const onCollapse = vi.fn<Collapse>();
    const section = renderSection(onCollapse);
    const [sub] = section.sub_sections.map(({ id }) => id);
    toggle(true);
    expect(onCollapse).toHaveBeenLastCalledWith(section.id, sub, false);
    toggle(false);
    expect(onCollapse).toHaveBeenLastCalledWith(section.id, sub, true);
  });

  it("sends nothing for a toggle event without a change", () => {
    const onCollapse = vi.fn<Collapse>();
    renderSection(onCollapse);
    toggle(false);
    expect(onCollapse).not.toHaveBeenCalled();
  });
});
