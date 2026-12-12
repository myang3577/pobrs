import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ItemCard } from "../ItemCard";
import type { ItemCardContent } from "../../../../backend/types";
import type { ItemCardSource } from "./item-cards";
import { ItemCardsProvider } from "./ItemCardsProvider";
import { parseItemCard } from "../../../../backend/validate/item-craft/card";

/** Index of the Physical Damage line in `RAW`. */
const DAMAGE_LINE = 8;
/** Index of the unknown line in `RAW`. */
const UNKNOWN_LINE = 9;
/** Index of a line of the item text, for a line that is off. */
const DEXTERITY_LINE = 10;

const RAW = [
  "Rarity: RARE",
  "Doom Edge",
  "Corsair Sword",
  "Quality: 20",
  "Physical Damage: 1-2",
  "Sockets: R-R",
  "LevelReq: 5",
  "Implicits: 0",
  "Adds (5-10) to (20-30) Physical Damage",
  "Unknown effect",
].join("\n");

const CARD: ItemCardContent = {
  lines: [
    {
      disabled: false,
      kind: "explicit",
      range_text: "Adds (5-10) to (20-30) Physical Damage",
      section: "explicit",
      source: DAMAGE_LINE,
      supported: true,
      text: "Adds 7 to 26 Physical Damage",
    },
    {
      disabled: false,
      kind: "explicit",
      range_text: "Unknown effect",
      section: "explicit",
      source: UNKNOWN_LINE,
      supported: false,
      text: "Unknown effect",
    },
    {
      disabled: true,
      kind: "crafted",
      range_text: "+20 to Dexterity",
      section: "explicit",
      source: DEXTERITY_LINE,
      supported: true,
      text: "+20 to Dexterity",
    },
  ],
  properties: [
    { label: "Physical Damage", modified: true, value: "50-120 (110.5 DPS)" },
    { label: "Attacks per Second", modified: false, value: "1.30" },
  ],
  requirements: ["Level 58", "81 Str"],
  usage: [],
};
const ITEM_ID = 7;
const CARDS = { [ITEM_ID]: CARD };
const NO_CARDS = {};

type ItemCardQuery = (rawText: string) => Promise<ItemCardContent>;

const toggleLine = vi.fn<(itemId: number, line: number) => Promise<boolean>>();

function renderCard(
  cards: Readonly<Record<string, ItemCardContent>>,
  itemCard: ItemCardQuery,
  ranges = false,
): void {
  render(
    <ItemCardsProvider
      cards={cards}
      compareItem={vi.fn<ItemCardSource["compareItem"]>()}
      itemAffixPreviews={vi.fn<ItemCardSource["itemAffixPreviews"]>()}
      itemCard={itemCard}
      rankItems={vi.fn<ItemCardSource["rankItems"]>()}
      revision={1}
      onToggleLine={toggleLine}
    >
      <ItemCard raw={RAW} itemId={ITEM_ID} ranges={ranges} toggleable />
    </ItemCardsProvider>,
  );
}

describe("computed item card", () => {
  it("shows computed numbers and rolled values of an item of the build", () => {
    const itemCard = vi.fn<ItemCardQuery>();
    renderCard(CARDS, itemCard);
    const stats = [...screen.getByLabelText("Item stats").children].map((row) => row.textContent);
    expect(stats).toStrictEqual([
      "Quality: +20%",
      "Physical Damage: 50-120 (110.5 DPS)",
      "Attacks per Second: 1.30",
      "Sockets: R-R",
      "Requires Level 58, 81 Str",
    ]);
    expect(screen.getByText("Adds 7 to 26 Physical Damage")).toBeDefined();
    expect(screen.getByText("1.30").className).toBe("item-card-base-value");
    expect(itemCard).not.toHaveBeenCalled();
  });

  it("shows what a flask, charm, or tincture does when it is used", () => {
    const usage = [{ modified: true, text: "Consumes 11 of 55 Charges on use" }];
    renderCard({ [ITEM_ID]: { ...CARD, usage } }, vi.fn<ItemCardQuery>());
    const stats = [...screen.getByLabelText("Item stats").children].map((row) => row.textContent);
    expect(stats).toContain("Consumes 11 of 55 Charges on use");
    expect(screen.getByText("Consumes 11 of 55 Charges on use").className).toContain(
      "item-card-value",
    );
  });

  it("marks lines that the calculation does not read and lines that are off", () => {
    renderCard(CARDS, vi.fn<ItemCardQuery>());
    const unsupported = screen.getByText("Unknown effect").closest("li");
    expect(unsupported?.className).toContain("item-mod-unsupported");
    expect(unsupported?.textContent).toBe("Unknown effect (not supported)");
    expect(screen.getByText("+20 to Dexterity").closest("li")?.className).toContain(
      "item-mod-disabled",
    );
  });

  it("turns a line off or on when the user clicks it", () => {
    renderCard(CARDS, vi.fn<ItemCardQuery>());
    fireEvent.click(screen.getByRole("button", { name: "Adds 7 to 26 Physical Damage" }));
    expect(toggleLine).toHaveBeenCalledWith(ITEM_ID, DAMAGE_LINE);
    const off = screen.getByRole("button", { name: "+20 to Dexterity" });
    expect(off.getAttribute("aria-pressed")).toBe("true");
  });

  it("shows a line that the item text does not hold as text, not as a button", () => {
    // The backend sends a line without an index as `"source": null`.
    const rune: unknown = JSON.parse(
      '{"disabled":false,"kind":"rune","range_text":"+12% to Fire Resistance",' +
        '"section":"explicit","source":null,"supported":true,"text":"+12% to Fire Resistance"}',
    );
    const card = parseItemCard({ ...CARD, lines: [...CARD.lines, rune] }, "item_card");
    renderCard({ [ITEM_ID]: card }, vi.fn<ItemCardQuery>());
    expect(screen.getByText("+12% to Fire Resistance").tagName).toBe("LI");
    expect(screen.queryByRole("button", { name: "+12% to Fire Resistance" })).toBeNull();
    expect(screen.getByRole("button", { name: "Adds 7 to 26 Physical Damage" })).toBeDefined();
  });

  it("asks the backend for other item text and keeps ranges in a database", async () => {
    const itemCard = vi.fn<ItemCardQuery>().mockResolvedValue(CARD);
    renderCard(NO_CARDS, itemCard, true);
    await screen.findByText("50-120 (110.5 DPS)");
    expect(itemCard).toHaveBeenCalledWith(RAW);
    expect(screen.getByText("Adds (5-10) to (20-30) Physical Damage")).toBeDefined();
  });

  it("shows the item text when the backend has no card", async () => {
    const itemCard = vi.fn<ItemCardQuery>().mockRejectedValue(new Error("no game data"));
    renderCard(NO_CARDS, itemCard);
    await vi.waitFor(() => {
      expect(itemCard).toHaveBeenCalledWith(RAW);
    });
    expect(screen.getByLabelText("Item stats").textContent).toContain("Physical Damage: 1-2");
  });
});
