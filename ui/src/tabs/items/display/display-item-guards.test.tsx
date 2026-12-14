// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Test bodies read as one sequence of user steps; IDs and counts read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AnointOption } from "../editor-tools/crafting/anoint/tree-notables";
import type { CraftEdit } from "./display-item-fixture";
import type { ItemCraftState } from "../../../backend/types";
import { TestControls } from "./display-item-fixture";
import { createDeferred } from "../../../testing/test-support";
import { treeFromNotables } from "../editor-tools/crafting/anoint/tree-notables-fixture";

const NOTABLES: readonly AnointOption[] = [{ id: 1, name: "Beef", stats: ["+30 to Strength"] }];

function renderControls(
  craft: Partial<ItemCraftState>,
  onUpdateCraft = vi.fn<CraftEdit>().mockResolvedValue(true),
): ReturnType<typeof render> {
  const withCatalyst = { catalyst: "Fertile", catalyst_quality: 10, quality: 12, ...craft };
  return render(
    <TestControls
      craft={withCatalyst}
      itemId={1}
      tree={treeFromNotables(NOTABLES)}
      onUpdateCraft={onUpdateCraft}
    />,
  );
}

function presentControls(): readonly string[] {
  const shown = ["Catalyst controls", "Influence controls", "Socket controls"].filter(
    (label) => screen.queryByLabelText(label) !== null,
  );
  if (screen.queryByRole("button", { name: "Anoint..." }) !== null) {
    return ["Anoint...", ...shown];
  }
  return shown;
}

describe("display item capability gates, rejected edits, and the in-flight lock", () => {
  it("gates Anoint, Catalyst, Influence, and Socket controls by item capabilities", () => {
    const body = renderControls({ base_name: "Astral Plate", can_catalyst: false });
    expect(presentControls()).toStrictEqual(["Influence controls", "Socket controls"]);
    body.unmount();

    const jewel = renderControls({
      base_name: "Cobalt Jewel",
      can_catalyst: false,
      can_socket: false,
      influence_options: [],
    });
    expect(presentControls()).toStrictEqual([]);
    jewel.unmount();

    renderControls({ anoint_slots: 1, base_name: "Onyx Amulet", can_socket: false });
    expect(presentControls()).toStrictEqual([
      "Anoint...",
      "Catalyst controls",
      "Influence controls",
    ]);
  });

  it("reverts quality and catalyst quality drafts when the backend rejects", async () => {
    renderControls({}, vi.fn<CraftEdit>().mockResolvedValue(false));
    const inputs = ["Item quality", "Catalyst quality"].map((label) =>
      screen.getByLabelText<HTMLInputElement>(label),
    );
    const drafts = ["25", "20"];
    for (const [index, input] of inputs.entries()) {
      fireEvent.change(input, { target: { value: drafts[index] } });
      fireEvent.blur(input);
    }
    await act(async () => {
      await Promise.resolve();
    });
    expect(inputs.map((input) => input.value)).toStrictEqual(["12", "10"]);
  });

  it("blocks double-click Remove and rapid Influence changes while an edit is pending", async () => {
    const first = createDeferred<boolean>();
    const second = createDeferred<boolean>();
    const onUpdateCraft = vi
      .fn<CraftEdit>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    renderControls(
      {
        mods: [
          { tag: "explicit", text: "+10 to Strength" },
          { tag: "explicit", text: "+50 to maximum Life" },
        ],
      },
      onUpdateCraft,
    );

    const removeBtn = screen.getByRole<HTMLButtonElement>("button", {
      name: "Remove modifier +10 to Strength",
    });
    fireEvent.click(removeBtn);
    fireEvent.click(removeBtn);
    expect([removeBtn.disabled, onUpdateCraft.mock.calls]).toStrictEqual([
      true,
      [[1, { remove_mod_index: 0 }]],
    ]);

    await act(async () => {
      first.resolve(true);
      await first.promise;
    });

    const firstInfluence = screen.getByLabelText<HTMLSelectElement>("Influence 1");
    const secondInfluence = screen.getByLabelText<HTMLSelectElement>("Influence 2");
    fireEvent.change(firstInfluence, { target: { value: "Shaper" } });
    fireEvent.change(secondInfluence, { target: { value: "Elder" } });
    expect([secondInfluence.disabled, onUpdateCraft.mock.calls]).toStrictEqual([
      true,
      [
        [1, { remove_mod_index: 0 }],
        [1, { influences: ["Shaper"] }],
      ],
    ]);

    await act(async () => {
      second.resolve(true);
      await second.promise;
    });
  });
});
