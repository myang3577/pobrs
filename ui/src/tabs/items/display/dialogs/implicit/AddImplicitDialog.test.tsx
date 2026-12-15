// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  AddImplicitRequest,
  ImplicitGroupOption,
  ItemImplicitOptions,
} from "../../../../../backend/types";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import { clickAndFlush, renderWithItemCards } from "../mod-dialog-test-support";
import { AddImplicitButton } from "./AddImplicitButton";
import type { ItemCardSource } from "../../../card/computed/item-cards";

afterEach(cleanup);

const ELDRITCH_OPTIONS: ItemImplicitOptions = {
  sources: [
    {
      groups: [
        {
          label: "+#% to Fire Resistance",
          mods: [
            {
              id: "ExarchFire1",
              label: "+(10-12)% to Fire Resistance",
              lines: ["+(10-12)% to Fire Resistance"],
            },
            {
              id: "ExarchFire2",
              label: "+(13-15)% to Fire Resistance",
              lines: ["+(13-15)% to Fire Resistance"],
            },
          ],
        },
      ],
      id: "exarch",
      label: "Searing Exarch",
    },
    { groups: [], id: "custom", label: "Custom" },
  ],
};

/** A Vestigial group; Gloves have several uniques with this same modifier. */
function rampageGroup(id: string, uniqueTitle: string): ImplicitGroupOption {
  return {
    label: "Rampage",
    mods: [{ id, label: "Rampage", lines: ["Rampage"], unique_title: uniqueTitle }],
  };
}

async function openImplicitDialog(
  itemId: number,
  options: ItemImplicitOptions,
): Promise<{
  readonly dialog: HTMLElement;
  readonly onAdd: ReturnType<
    typeof vi.fn<(itemId: number, request: AddImplicitRequest) => Promise<boolean>>
  >;
}> {
  const onAdd = vi
    .fn<(itemId: number, request: AddImplicitRequest) => Promise<boolean>>()
    .mockResolvedValue(true);
  renderWithItemCards(
    <AddImplicitButton itemId={itemId} loaded disabled={false} onAddImplicit={onAdd} />,
    {
      implicitModPreviews: vi
        .fn<NonNullable<ItemCardSource["implicitModPreviews"]>>()
        .mockResolvedValue({ slot: "Helmet", texts: ["Rarity: RARE\nHelm\nHubris Circlet"] }),
      itemImplicitOptions: vi
        .fn<NonNullable<ItemCardSource["itemImplicitOptions"]>>()
        .mockResolvedValue(options),
    },
  );
  await clickAndFlush(screen.getByRole("button", { name: "Add Implicit..." }));
  return { dialog: screen.getByRole("dialog", { name: "Add Implicit to Item" }), onAdd };
}

describe("addImplicitButton and AddImplicitDialog", () => {
  it("submits Searing Exarch Type+Modifier implicits", async () => {
    const { dialog, onAdd } = await openImplicitDialog(4, ELDRITCH_OPTIONS);
    expect(within(dialog).getByLabelText("Type:")).toBeDefined();
    fireEvent.change(within(dialog).getByLabelText("Modifier:"), {
      target: { value: "ExarchFire2" },
    });
    await clickAndFlush(within(dialog).getByRole("button", { name: "Add" }));
    expect(onAdd).toHaveBeenCalledWith(4, { mod_id: "ExarchFire2", source: "exarch" });
  });

  it("switches to Custom source and submits custom implicit text", async () => {
    const { dialog, onAdd } = await openImplicitDialog(4, ELDRITCH_OPTIONS);
    fireEvent.change(within(dialog).getByLabelText("Source:"), { target: { value: "custom" } });
    expect(within(dialog).queryByLabelText("Type:")).toBeNull();
    fireEvent.change(within(dialog).getByLabelText("Modifier:"), {
      target: { value: "+10 to all Attributes" },
    });
    await clickAndFlush(within(dialog).getByRole("button", { name: "Add" }));
    expect(onAdd).toHaveBeenCalledWith(4, { source: "custom", text: "+10 to all Attributes" });
  });

  it("renders Vestigial with single Modifier drop-down and unique source name", async () => {
    const options: ItemImplicitOptions = {
      sources: [
        {
          groups: [
            rampageGroup("DivergentRampageShadows", "Shadows and Dust"),
            rampageGroup("DivergentRampageFlesh", "Flesh and Spirit"),
          ],
          id: "vestigial",
          label: "Vestigial",
        },
        { groups: [], id: "custom", label: "Custom" },
      ],
    };
    const { dialog, onAdd } = await openImplicitDialog(6, options);
    expect(within(dialog).queryByLabelText("Type:")).toBeNull();
    expect(within(dialog).getByText("Source: Shadows and Dust")).toBeDefined();
    fireEvent.change(within(dialog).getByLabelText("Modifier:"), {
      target: { value: "DivergentRampageFlesh" },
    });
    expect(within(dialog).getByText("Source: Flesh and Spirit")).toBeDefined();
    await clickAndFlush(within(dialog).getByRole("button", { name: "Add" }));
    expect(onAdd).toHaveBeenCalledWith(6, {
      mod_id: "DivergentRampageFlesh",
      source: "vestigial",
    });
  });
});
