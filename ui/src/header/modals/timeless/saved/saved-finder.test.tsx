import type { SavedTimelessFinder, TimelessJewelTypeOption } from "../../../../backend/types";
import { changedSaved, savedConqueror, savedOptions } from "./saved-finder";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { DEFAULT_TIMELESS_FINDER } from "../../../../backend/build-files/view-state";
import type { TimelessFinderActions } from "../TimelessFinderButton";
import { TimelessFinderButton } from "../TimelessFinderButton";
import { finderMock } from "../finder-test-support";

const GLORIOUS_VANITY = 1;
const KARUI = 2;
const ABYSS_TECROD = 7;
const MILITANT_FAITH = 4;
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

const WITH_LISTS: SavedTimelessFinder = {
  ...LETHAL_PRIDE,
  search_list: "karui_notable_strength, 2, 0, 250\nkarui_notable_unknown, 1, 0, 0",
  search_list_fallback: "karui_notable_double_damage, -1.5, 0, 0",
};
/** The changes of the list test that the finder saves. */
const SAVES = 2;
const MANA_COST_EFFICIENCY = 15;
const BRAND_DAMAGE = 3;
/** The index of the saved fallback weight mode 2. */
const SECOND_STAT = 1;
const MILITANT_FAITH_SAVED: SavedTimelessFinder = {
  ...LETHAL_PRIDE,
  conqueror: 1,
  devotion_variant1: MANA_COST_EFFICIENCY,
  fallback_weight_mode: 2,
  jewel_type: MILITANT_FAITH,
  search_list: "",
  socket_allocate: true,
};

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

/** Opens the finder of a build with the saved state `saved`, and returns its actions. */
async function openSaved(saved: SavedTimelessFinder): Promise<TimelessFinderActions> {
  const actions = await savedFinder(saved);
  render(<TimelessFinderButton actions={actions} buildScope="first" game="poe1" />);
  fireEvent.click(screen.getByRole("button", { name: "Find Timeless Jewel" }));
  return actions;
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

  it("shows the saved search lists", async () => {
    await openSaved(WITH_LISTS);
    const minimum = await screen.findByLabelText("Minimum Node Weight for Strength");
    expect(minimum).toHaveProperty("value", "250");
    expect(screen.getByLabelText("Weight for Strength")).toHaveProperty("value", "2");
    const fallback = screen.getByLabelText("Fallback weight for Double Damage");
    expect(fallback).toHaveProperty("value", "-1.5");
  });

  it("writes the rows of a list after a change, as upstream writes its table", async () => {
    const actions = await openSaved(WITH_LISTS);
    const minimum = await screen.findByLabelText("Minimum Node Weight for Strength");
    fireEvent.change(minimum, { target: { value: "Required" } });
    // The row of a passive that the jewel cannot give is left out, as the search leaves it out.
    const required = { ...WITH_LISTS, search_list: "karui_notable_strength, 2, 0, required" };
    expect(actions.onSave).toHaveBeenLastCalledWith(required);
    const fallback = screen.getByLabelText("Fallback weight for Double Damage");
    fireEvent.change(fallback, { target: { value: "4" } });
    expect(actions.onSave).toHaveBeenLastCalledWith({
      ...required,
      search_list_fallback: "karui_notable_double_damage, 4, 0, 0",
    });
    // A weight that is not a number is not saved.
    fireEvent.change(minimum, { target: { value: "" } });
    expect(actions.onSave).toHaveBeenCalledTimes(SAVES);
  });

  it("shows the Devotion modifiers, the fallback weight mode, and Socket Jewel", async () => {
    await openSaved(MILITANT_FAITH_SAVED);
    const first = await screen.findByLabelText("First Devotion modifier");
    // Upstream saves the position in its list: 15 is Mana Cost Efficiency.
    expect(first).toHaveProperty("value", String(MANA_COST_EFFICIENCY));
    expect(within(first).getByRole("option", { name: "Mana Cost Efficiency" })).toHaveProperty(
      "selected",
      true,
    );
    const mode = screen.getByLabelText<HTMLSelectElement>("Fallback Weight Mode");
    expect(mode.selectedIndex).toBe(SECOND_STAT);
    const socketJewel = screen.getByRole("checkbox", { name: "Socket Jewel" });
    expect(socketJewel).toHaveProperty("checked", true);
  });

  it("saves the Devotion modifiers, the fallback weight mode, and Socket Jewel", async () => {
    const actions = await openSaved(MILITANT_FAITH_SAVED);
    const second = await screen.findByLabelText("Second Devotion modifier");
    fireEvent.change(second, { target: { value: String(BRAND_DAMAGE) } });
    const devotion = { ...MILITANT_FAITH_SAVED, devotion_variant2: BRAND_DAMAGE };
    expect(actions.onSave).toHaveBeenLastCalledWith(devotion);
    const mode = screen.getByLabelText<HTMLSelectElement>("Fallback Weight Mode");
    const [firstStat] = mode.options;
    fireEvent.change(mode, { target: { value: firstStat?.value } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Socket Jewel" }));
    expect(actions.onSave).toHaveBeenLastCalledWith({
      ...devotion,
      fallback_weight_mode: 1,
      socket_allocate: false,
    });
  });
});
