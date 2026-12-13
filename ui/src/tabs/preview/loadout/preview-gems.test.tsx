import { demoBaseGroup, makeExplodeGroup, makeMixedGemBuild } from "./loadout-test-fixtures";
import { describe, expect, it } from "vitest";
import { render, screen, within } from "@testing-library/react";
import type { PreviewGemGroup } from "./preview-gems";
import { PreviewGems } from "./PreviewGems";
import { buildPreviewGemGroups } from "./preview-gems";
import { demoBuild } from "../../../backend/mock-demo";

const EMPTY_GROUPS: readonly PreviewGemGroup[] = [];

describe(PreviewGems, () => {
  it("marks the main socket group and orders active gems before supports", () => {
    render(<PreviewGems groups={buildPreviewGemGroups(makeMixedGemBuild())} />);
    const mainGroup = screen.getByRole("article", { name: "Main" });

    expect(mainGroup.dataset.main).toBe("true");
    expect(within(mainGroup).getByText("Main", { selector: ".skill-main-badge" })).toBeInstanceOf(
      HTMLElement,
    );
    expect(
      within(mainGroup)
        .getAllByRole("listitem")
        .map((row) => row.textContent),
    ).toStrictEqual(["Cleave20/20", "Hypothermia20/20", "Arcane Surge20/0", "Empower20/0"]);
  });

  it("applies gem attribute color classes", () => {
    render(<PreviewGems groups={buildPreviewGemGroups(makeMixedGemBuild())} />);
    const mainGroup = screen.getByRole("article", { name: "Main" });

    expect(within(mainGroup).getByText("Cleave").className).toContain("gem-color-str");
    expect(within(mainGroup).getByText("Hypothermia").className).toContain("gem-color-dex");
    expect(within(mainGroup).getByText("Arcane Surge").className).toContain("gem-color-int");
    expect(within(mainGroup).getByText("Empower").className).toContain("gem-color-none");
  });

  it("dims disabled groups and disabled gems, and labels granted groups", () => {
    render(<PreviewGems groups={buildPreviewGemGroups(makeMixedGemBuild())} />);
    const mainGroup = screen.getByRole("article", { name: "Main" });
    const [, disabledGemRow] = within(mainGroup).getAllByRole("listitem");
    const disabledGroup = screen.getByRole("article", { name: "Auras" });
    const grantedGroup = screen.getByRole("article", { name: "Body Armour" });

    expect(disabledGemRow?.dataset.disabled).toBe("true");
    expect(disabledGemRow?.className).toContain("preview-gem-disabled");
    expect(disabledGroup.dataset.disabled).toBe("true");
    expect(disabledGroup.className).toContain("preview-gem-group-disabled");
    expect(within(grantedGroup).getByText("Source: Fenumus' Shroud")).toBeInstanceOf(HTMLElement);
  });

  it("renders synthetic Explode groups with their resolved active skill name", () => {
    const base = demoBuild("poe1", true);
    const explodeBuild = {
      ...base,
      skills: [makeExplodeGroup(demoBaseGroup(base))],
    };

    render(<PreviewGems groups={buildPreviewGemGroups(explodeBuild)} />);
    const group = screen.getByRole("article", { name: "On Kill Monster Explosion" });
    expect(within(group).getByText("Enemy Explode")).toBeInstanceOf(HTMLElement);
    expect(within(group).getByText("Source: Explode")).toBeInstanceOf(HTMLElement);
  });

  it("shows an empty state when there are no skill groups", () => {
    render(<PreviewGems groups={EMPTY_GROUPS} />);
    expect(screen.getByText("No skill groups.")).toBeInstanceOf(HTMLElement);
  });
});
