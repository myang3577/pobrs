import type { SavedTimelessFinder, TimelessJewelTypeOption } from "../../../../backend/types";
import { changedSaved, savedConqueror, savedOptions } from "./saved-finder";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { DEFAULT_TIMELESS_FINDER } from "../../../../backend/build-files/view-state";
import type { TimelessFinderActions } from "../TimelessFinderButton";
import { TimelessFinderButton } from "../TimelessFinderButton";
import { finderMock } from "../finder-test-support";

const GLORIOUS_VANITY = 1;
const KARUI = 2;
const ABYSS_TECROD = 7;
const RAKIATA = 3;
const AKOYA = 4;
const SOCKET = 26_725;

const LETHAL_PRIDE: SavedTimelessFinder = {
  ...DEFAULT_TIMELESS_FINDER,
  conqueror: RAKIATA,
  jewel_type: KARUI,
  search_list: "karui_notable_add_strength, 1, 0, 0",
  socket: -1,
  socket_filter: true,
  socket_filter_distance: 4,
};

function jewel(id: number, names: readonly string[]): TimelessJewelTypeOption {
  const conquerors = names.map((name) => ({
    keystone: name,
    lut_available: true,
    name,
    variant_text: name,
  }));
  return { conquerors, id, item_name: "", name: "", seed_max: 1, seed_min: 1, seed_step: 1 };
}

const KARUI_JEWEL = jewel(KARUI, ["Kaom", "Rakiata", "Akoya"]);

/** The actions of a finder for a build with the saved state `saved`. */
async function savedFinder(saved: SavedTimelessFinder): Promise<TimelessFinderActions> {
  const mock = await finderMock();
  return {
    findTimelessSeeds: mock.findTimelessSeeds,
    onApply: vi.fn<TimelessFinderActions["onApply"]>(),
    onSave: vi.fn<TimelessFinderActions["onSave"]>(),
    saved,
    timelessFallbackWeights: mock.timelessFallbackWeights,
    timelessFinderCatalog: mock.timelessFinderCatalog,
  };
}

describe("the saved state of the timeless finder", () => {
  it("gives the options, with the defaults for Any conqueror and all sockets", () => {
    expect(savedOptions(LETHAL_PRIDE)).toStrictEqual({
      allocatedOnly: true,
      conqueror: "",
      jewelType: KARUI,
      nodeDistance: 4,
      protectedNodes: [],
      socketId: undefined,
    });
    expect(savedConqueror(KARUI_JEWEL, LETHAL_PRIDE)?.name).toBe("Rakiata");
    expect(savedConqueror(KARUI_JEWEL, { ...LETHAL_PRIDE, conqueror: 1 })).toBeUndefined();
    // The Abyss jewels have no `Any`.
    const abyss = { ...LETHAL_PRIDE, conqueror: 1, jewel_type: ABYSS_TECROD };
    expect(savedConqueror(jewel(ABYSS_TECROD, ["Tecrod"]), abyss)?.name).toBe("Tecrod");
  });

  it("changes as upstream's controls change it", () => {
    const context = { jewel: KARUI_JEWEL, options: savedOptions(LETHAL_PRIDE) };
    expect(changedSaved(LETHAL_PRIDE, { conqueror: "Akoya" }, context)).toStrictEqual({
      ...LETHAL_PRIDE,
      conqueror: AKOYA,
    });
    expect(changedSaved(LETHAL_PRIDE, { socketId: SOCKET }, context).socket).toBe(SOCKET);
    // A new jewel type selects the first conqueror and clears the search lists.
    expect(changedSaved(LETHAL_PRIDE, { jewelType: 1 }, context)).toStrictEqual({
      ...LETHAL_PRIDE,
      conqueror: 1,
      jewel_type: 1,
      search_list: "",
    });
    // The first change of a new build writes what upstream sets when the finder opens.
    const fresh = {
      jewel: jewel(GLORIOUS_VANITY, ["Doryani"]),
      options: savedOptions(DEFAULT_TIMELESS_FINDER),
    };
    expect(changedSaved(DEFAULT_TIMELESS_FINDER, { allocatedOnly: true }, fresh)).toStrictEqual({
      ...DEFAULT_TIMELESS_FINDER,
      conqueror: 1,
      jewel_type: 1,
      socket: -1,
      socket_filter: true,
    });
  });

  it("opens the finder with the saved options and saves a change", async () => {
    const actions = await savedFinder(LETHAL_PRIDE);
    render(<TimelessFinderButton actions={actions} buildScope="first" game="poe1" />);
    fireEvent.click(screen.getByRole("button", { name: "Find Timeless Jewel" }));
    const rakiata = await screen.findByRole("option", { name: /^Rakiata/u });
    expect(rakiata).toHaveProperty("selected", true);
    expect(screen.getByRole("option", { name: "Lethal Pride" })).toHaveProperty("selected", true);
    const filter = screen.getByRole("checkbox", { name: "Only allocated nodes" });
    expect(filter).toHaveProperty("checked", true);
    fireEvent.change(screen.getByLabelText("Conqueror"), { target: { value: "Akoya" } });
    expect(actions.onSave).toHaveBeenLastCalledWith({ ...LETHAL_PRIDE, conqueror: AKOYA });
  });
});
