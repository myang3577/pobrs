// Counts of rendered lines read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { ItemCard } from "./ItemCard";

const RARE = [
  "Rarity: RARE",
  "Doom Bite",
  "Steel Ring",
  "Quality: 20",
  "Implicits: 1",
  "+10 to Strength",
  "+50 to maximum Life",
  "{crafted}+12% to Fire Resistance",
  "{fractured}+20 to Dexterity",
].join("\n");

describe(ItemCard, () => {
  it("colors the card by rarity", () => {
    for (const [rarity, className] of [
      ["UNIQUE", "item-card-unique"],
      ["RARE", "item-card-rare"],
      ["MAGIC", "item-card-magic"],
      ["NORMAL", "item-card-normal"],
    ] as const) {
      const { unmount } = render(<ItemCard raw={`Rarity: ${rarity}\nName\nBase`} />);
      expect(screen.getByLabelText("Item card").className).toContain(className);
      unmount();
    }
  });

  it("shows name, base type, stats, and mod groups", () => {
    render(<ItemCard raw={RARE} />);
    expect(screen.getByText("Doom Bite").className).toBe("item-card-name");
    expect(screen.getByText("Steel Ring").className).toBe("item-card-base");
    expect(screen.getByLabelText("Item stats").textContent).toContain("Quality: +20%");
    expect(screen.getByLabelText("Implicits").textContent).toBe("+10 to Strength");
    expect(screen.getByLabelText("Modifiers").children).toHaveLength(3);
  });

  it("marks crafted and fractured mods with their own classes", () => {
    render(<ItemCard raw={RARE} />);
    expect(screen.getByText("+12% to Fire Resistance").className).toContain("item-mod-crafted");
    expect(screen.getByText("+20 to Dexterity").className).toContain("item-mod-fractured");
    expect(screen.getByText("+50 to maximum Life").className).toContain("item-mod-explicit");
  });

  it("omits empty groups", () => {
    render(<ItemCard raw={"Rarity: NORMAL\nSteel Ring"} />);
    expect(screen.queryByLabelText("Implicits")).toBeNull();
    expect(screen.queryByLabelText("Item stats")).toBeNull();
  });

  it("renders no base type line for a Magic item", () => {
    const { container } = render(
      <ItemCard raw={"Rarity: MAGIC\nFiery Ruby of the Fox\n+1 to all"} />,
    );
    expect(container.querySelector(".item-card-base")).toBeNull();
    expect(screen.getByText("Fiery Ruby of the Fox").className).toBe("item-card-name");
  });

  it("hides percentile metadata while rendering influence badges, catalyst header, and runes", () => {
    render(
      <ItemCard
        raw={[
          "Rarity: RARE",
          "Doom Plate",
          "Astral Plate",
          "Shaper Item",
          "Elder Item",
          "Catalyst: Fertile",
          "CatalystQuality: 20",
          "Rune: Iron Rune",
          "ArmourBasePercentile: 0.85",
          "Armour: 800",
          "Implicits: 0",
          "+50 to maximum Life",
        ].join("\n")}
      />,
    );
    expect(screen.queryByText(/Percentile/u)).toBeNull();
    expect(screen.getByLabelText("Item influences").textContent).toBe("ShaperElder");
    expect(screen.getByLabelText("Item stats").textContent).toContain("Catalyst: Fertile (+20%)");
    expect(screen.getByLabelText("Socketed runes").textContent).toContain("Rune: Iron Rune");
    expect(screen.getByLabelText("Modifiers").children).toHaveLength(1);
  });
});
