// Socket counts read clearer as literals. Each test renders one craft state.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-object-as-prop */

import type { ItemCraftPatch, ItemCraftState, SocketLimits } from "../../../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { SocketColorControls } from "./SocketColorControls";
import { parseMockItemCraftState } from "../../../../../backend/mock-build/item-controls";

type Patch = (patch: ItemCraftPatch) => Promise<boolean>;

function renderSockets(sockets: string, limits: SocketLimits): ReturnType<typeof vi.fn<Patch>> {
  const onPatch = vi.fn<Patch>().mockResolvedValue(true);
  const craftState: ItemCraftState = {
    ...parseMockItemCraftState("poe1", "Rarity: RARE\nDoom Grip\nFingerless Silk Gloves"),
    socket_limits: limits,
    sockets,
  };
  render(
    <SocketColorControls game="poe1" craftState={craftState} disabled={false} onPatch={onPatch} />,
  );
  return onPatch;
}

function colourBoxes(): readonly string[] {
  return screen.queryAllByRole("combobox").map((box) => box.getAttribute("aria-label") ?? "");
}

describe(SocketColorControls, () => {
  it("shows the linked sockets of the base and no '+' at its socket limit", () => {
    renderSockets("G-G-G-G", { abyssal: 0, new_color: "G", selectable: 4 });

    expect(colourBoxes()).toHaveLength(4);
    expect(screen.getAllByRole("checkbox")).toHaveLength(3);
    expect(screen.queryByRole("button", { name: "Add socket" })).toBeNull();
  });

  it("adds a socket of the base colour below the limit", () => {
    const onPatch = renderSockets("R-B", { abyssal: 0, new_color: "G", selectable: 4 });

    fireEvent.click(screen.getByRole("button", { name: "Add socket" }));

    expect(onPatch).toHaveBeenCalledWith({ sockets: "R-B G" });
  });

  it("adds a socket before the abyssal sockets, which have no colour box", () => {
    const onPatch = renderSockets("R-R A", { abyssal: 1, new_color: "R", selectable: 3 });

    expect(colourBoxes()).toStrictEqual(["Socket 1 colour", "Socket 2 colour"]);
    fireEvent.click(screen.getByRole("button", { name: "Add socket" }));

    expect(onPatch).toHaveBeenCalledWith({ sockets: "R-R R A" });
  });

  it("shows no socket controls for an item that can have no sockets", () => {
    renderSockets("", { abyssal: 0, new_color: "R", selectable: 0 });

    expect(screen.queryByLabelText("Socket controls")).toBeNull();
  });
});
