// Test helpers for Enchant Item, Corrupt Item, and Add Implicit dialog component tests.
/* oxlint-disable typescript/prefer-readonly-parameter-types, unicorn/no-null */

import { act, fireEvent, render } from "@testing-library/react";
import type { ItemCardSource } from "../../card/computed/item-cards";
import { ItemCards } from "../../card/computed/item-cards";
import type { ReactNode } from "react";
import { createElement } from "react";
import { vi } from "vitest";

const DEFAULT_REVISION = 1;

function baseCardSource(): ItemCardSource {
  return {
    cards: {},
    compareItem: vi.fn<ItemCardSource["compareItem"]>().mockResolvedValue([]),
    itemAffixPreviews: vi
      .fn<ItemCardSource["itemAffixPreviews"]>()
      .mockResolvedValue({ slot: null, texts: [] }),
    itemCard: vi.fn<ItemCardSource["itemCard"]>(),
    onToggleLine: vi.fn<ItemCardSource["onToggleLine"]>().mockResolvedValue(true),
    rankItems: vi.fn<ItemCardSource["rankItems"]>().mockResolvedValue([]),
    revision: DEFAULT_REVISION,
  };
}

/** Renders a mod dialog component wrapped in `ItemCards.Provider`. */
function renderWithItemCards(
  element: ReactNode,
  overrides: Partial<ItemCardSource> = {},
): ReturnType<typeof render> {
  const value: ItemCardSource = { ...baseCardSource(), ...overrides };
  return render(createElement(ItemCards.Provider, { value }, element));
}

/** Clicks `target` and flushes one microtask turn for async dialog queries. */
async function clickAndFlush(target: HTMLElement): Promise<void> {
  await act(async () => {
    fireEvent.click(target);
    await Promise.resolve();
  });
}

/** Returns the `value` list of all `<option>` children of a `<select>`. */
function selectOptionValues(select: HTMLSelectElement): string[] {
  return [...select.options].map((opt) => opt.value);
}

export { clickAndFlush, renderWithItemCards, selectOptionValues };
