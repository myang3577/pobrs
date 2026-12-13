import { describe, expect, it } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { makeBuild, makeItem, makeRarityBuild } from "./loadout-test-fixtures";
import { PreviewGear } from "./PreviewGear";
import type { PreviewGearEntry } from "./preview-gear";
import { buildPreviewGear } from "./preview-gear";

const EMPTY_ITEMS: readonly PreviewGearEntry[] = [];

function makeInactiveFlaskItems(): readonly PreviewGearEntry[] {
  return buildPreviewGear(
    makeBuild("poe1", {
      items: [
        makeItem("poe1", {
          active: false,
          id: 1,
          mod: "Recovers 2400 Life over 3.50 seconds",
          rarity: "MAGIC",
          slot: "Flask 1",
          title: "Divine Life Flask",
        }),
      ],
    }),
  );
}

describe(PreviewGear, () => {
  it("applies rarity color classes from the Items tab", () => {
    render(<PreviewGear items={buildPreviewGear(makeRarityBuild())} />);
    const gearRegion = screen.getByRole("region", { name: "Gear" });

    expect(within(gearRegion).getByRole("button", { name: "Rusted Sword" }).className).toContain(
      "item-card-normal",
    );
    expect(within(gearRegion).getByRole("button", { name: "Sturdy Helm" }).className).toContain(
      "item-card-magic",
    );
    expect(within(gearRegion).getByRole("button", { name: "Eagle Coat" }).className).toContain(
      "item-card-rare",
    );
    expect(within(gearRegion).getByRole("button", { name: "Mageblood" }).className).toContain(
      "item-card-unique",
    );
  });

  it("shows the item card on hover and hides it on mouse leave", () => {
    render(<PreviewGear items={buildPreviewGear(makeRarityBuild())} />);
    const rareButton = screen.getByRole("button", { name: "Eagle Coat" });
    expect(screen.queryByRole("tooltip")).toBeNull();

    fireEvent.mouseEnter(rareButton);
    const tooltip = screen.getByRole("tooltip");
    expect(within(tooltip).getByRole("article", { name: "Eagle Coat" }).textContent).toContain(
      "+88 to maximum Life",
    );

    fireEvent.mouseLeave(rareButton);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("links hover tooltips via aria-describedby and dismisses them on document Escape", () => {
    render(<PreviewGear items={buildPreviewGear(makeRarityBuild())} />);
    const rareButton = screen.getByRole("button", { name: "Eagle Coat" });
    expect(rareButton.getAttribute("aria-describedby")).toBeNull();

    fireEvent.mouseEnter(rareButton);
    const tooltip = screen.getByRole("tooltip");
    expect(tooltip.id).not.toBe("");
    expect(rareButton.getAttribute("aria-describedby")).toBe(tooltip.id);

    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(rareButton.getAttribute("aria-describedby")).toBeNull();
  });

  it("shows the item card on keyboard focus with aria-describedby and closes it on Escape", () => {
    render(<PreviewGear items={buildPreviewGear(makeRarityBuild())} />);
    const rareButton = screen.getByRole("button", { name: "Eagle Coat" });

    fireEvent.focus(rareButton);
    const tooltip = screen.getByRole("tooltip");
    expect(rareButton.getAttribute("aria-describedby")).toBe(tooltip.id);
    expect(tooltip.textContent).toContain("Eagle Coat");

    fireEvent.keyDown(rareButton, { key: "Escape" });
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("renders inactive consumables with a sibling hover tooltip outside the dimmed labels", () => {
    render(<PreviewGear items={makeInactiveFlaskItems()} />);
    const row = screen.getByRole("listitem");
    const flaskButton = within(row).getByRole("button", { name: "Divine Life Flask" });
    fireEvent.mouseEnter(flaskButton);
    const tooltip = within(row).getByRole("tooltip");

    expect(row.dataset.inactive).toBe("true");
    expect(row.className).toContain("preview-gear-row-inactive");
    expect(within(row).getByText("Flask 1").parentElement).toBe(row);
    expect(flaskButton.parentElement).toBe(row);
    expect(tooltip.parentElement).toBe(row);
  });

  it("shows an empty state when no items are equipped", () => {
    render(<PreviewGear items={EMPTY_ITEMS} />);
    expect(screen.getByText("No equipped items.")).toBeInstanceOf(HTMLElement);
  });
});
