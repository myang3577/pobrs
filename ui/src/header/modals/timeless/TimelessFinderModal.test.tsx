// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, vitest/max-expects */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

/* oxlint-disable react-perf/jsx-no-new-object-as-prop, vitest/no-conditional-in-test */

import type {
  IpcClient,
  TimelessFinderCatalog,
  TimelessSeedSearchResult,
} from "../../../backend/types";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_TIMELESS_FINDER } from "../../../backend/build-files/view-state";
import type { TimelessFinderActions } from "./TimelessFinderButton";
import { TimelessFinderButton } from "./TimelessFinderButton";
import { createDeferred } from "../../../testing/test-support";
import { createMockClient } from "../../../backend/mock-backend";

const DOUBLE_DAMAGE = /5% chance to deal Double Damage/u;
const SUMMARY = "Scanned 4 seeds · 2 matches (showing top 2)";
const APPLIED = undefined;
const OPEN = "Find Timeless Jewel";
const DIALOG = "Timeless Jewel Seed Finder";

function button(name: string | RegExp): HTMLElement {
  return screen.getByRole("button", { name });
}

function change(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

function searchButton(): HTMLButtonElement {
  const element = button("Search Seeds");
  if (!(element instanceof HTMLButtonElement)) {
    throw new TypeError("Search Seeds must be a button");
  }
  return element;
}

async function finderActions(): Promise<TimelessFinderActions> {
  const mock = createMockClient();
  await mock.loadGameData("poe1", "/data");
  await mock.importBuild("<PathOfBuilding/>", "new");
  return {
    findTimelessSeeds: mock.findTimelessSeeds,
    onApply: vi.fn<TimelessFinderActions["onApply"]>().mockResolvedValue(APPLIED),
    onSave: vi.fn<TimelessFinderActions["onSave"]>(),
    saved: DEFAULT_TIMELESS_FINDER,
    timelessFallbackWeights: mock.timelessFallbackWeights,
    timelessFinderCatalog: mock.timelessFinderCatalog,
  };
}

async function selectLethalPride(): Promise<void> {
  await screen.findByRole("option", { name: "Lethal Pride" });
  change("Jewel Type", "2");
  await screen.findByRole("button", { name: DOUBLE_DAMAGE });
}

async function startSearch(): Promise<void> {
  await selectLethalPride();
  fireEvent.click(button(DOUBLE_DAMAGE));
  fireEvent.click(searchButton());
}

function openFinder(actions: TimelessFinderActions): ReturnType<typeof render> {
  const view = render(<TimelessFinderButton actions={actions} buildScope="first" game="poe1" />);
  fireEvent.click(button(OPEN));
  return view;
}

describe("timeless Jewel Seed Finder", () => {
  it("loads the catalog, changes conquerors and mods, and marks missing tables", async () => {
    const actions = await finderActions();
    const first = createDeferred<TimelessFinderCatalog>();
    const load = vi
      .fn<IpcClient["timelessFinderCatalog"]>()
      .mockImplementation(actions.timelessFinderCatalog)
      .mockReturnValueOnce(first.promise);
    openFinder({ ...actions, timelessFinderCatalog: load });

    expect(screen.getByRole("status").textContent).toContain("Loading jewel catalog");
    expect(searchButton().disabled).toBe(true);
    await act(async () => {
      first.resolve(await actions.timelessFinderCatalog(1));
    });
    expect(screen.getByRole("option", { name: /Doryani/u })).toHaveProperty("selected", true);
    expect(button(/Cult of Blood/u)).toBeDefined();
    expect(
      screen.getByRole("option", { name: /unallocated · 1\/1 notables allocated/u }),
    ).toBeDefined();

    await selectLethalPride();
    expect(screen.getByRole("option", { name: "Kaom (Strength of Blood)" })).toHaveProperty(
      "selected",
      true,
    );
    expect(screen.queryByRole("button", { name: /Cult of Blood/u })).toBeNull();
    expect(load.mock.calls).toStrictEqual([[1], [2]]);

    change("Jewel Type", "6");
    await screen.findByText("Lookup table missing for Heroic Tragedy.");
    expect(searchButton().disabled).toBe(true);
  });

  it("adds, edits, and removes filters and validates search input", async () => {
    const actions = await finderActions();
    const search = vi
      .fn<IpcClient["findTimelessSeeds"]>()
      .mockImplementation(actions.findTimelessSeeds);
    openFinder({ ...actions, findTimelessSeeds: search });
    await selectLethalPride();

    change("Desired Stats / Notables", "chance to deal");
    expect(screen.queryByRole("button", { name: /\+20 to Strength/u })).toBeNull();
    fireEvent.click(button(DOUBLE_DAMAGE));
    const weightInput = screen.getByLabelText<HTMLInputElement>("Weight for Double Damage");
    expect(weightInput.value).toBe("1");
    // Lethal Pride has fixed stats, so a filter has one weight.
    expect(screen.queryByLabelText("Second weight for Double Damage")).toBeNull();
    fireEvent.change(weightInput, { target: { value: "." } });
    expect(weightInput.value).toBe(".");
    expect(searchButton().disabled).toBe(true);
    fireEvent.change(weightInput, { target: { value: ".5" } });
    expect(weightInput.value).toBe(".5");
    expect(searchButton().disabled).toBe(false);
    change("Weight for Double Damage", "-1");
    expect(searchButton().disabled).toBe(false);
    change("Weight for Double Damage", "2.5");
    // `Required` asks for any positive score (`desiredNode[4] = 0.001`).
    change("Minimum Node Weight for Double Damage", "Required");
    change("Conqueror", "Rakiata");
    fireEvent.click(screen.getByRole("checkbox", { name: "Only allocated nodes" }));
    fireEvent.click(searchButton());
    expect(search).toHaveBeenCalledExactlyOnceWith({
      allocated_only: true,
      conqueror: "Rakiata",
      fallback_filters: [],
      filters: [
        { min_weight: 0.001, mod_id: "karui_notable_double_damage", second_weight: 0, weight: 2.5 },
      ],
      jewel_type: 2,
      node_distance: 0,
      protected_nodes: [],
      socket_node_id: 8,
      unweighted_desired_ids: [],
    });
    await screen.findByText(SUMMARY);
    fireEvent.click(button("Remove Double Damage"));
    expect(searchButton().disabled).toBe(true);
    expect(screen.queryByText(SUMMARY)).toBeNull();
    expect(button(DOUBLE_DAMAGE)).toBeDefined();
  });

  it("weighs the second roll of a filter of a jewel that rolls its stats", async () => {
    const actions = await finderActions();
    const search = vi
      .fn<IpcClient["findTimelessSeeds"]>()
      .mockImplementation(actions.findTimelessSeeds);
    openFinder({ ...actions, findTimelessSeeds: search });
    // Glorious Vanity is the first jewel type.
    fireEvent.click(await screen.findByRole("button", { name: /^Cult of Blood/u }));
    change("Second weight for Cult of Blood", "3");
    fireEvent.click(searchButton());

    expect(search).toHaveBeenCalledWith(
      expect.objectContaining({
        filters: [{ min_weight: 0, mod_id: "vaal_notable_life", second_weight: 3, weight: 1 }],
        jewel_type: 1,
      }),
    );
  });

  it("renders ranked rows and details, shows an apply error, and closes on success", async () => {
    const onApply = vi
      .fn<TimelessFinderActions["onApply"]>()
      .mockResolvedValueOnce("Cannot apply this seed.")
      .mockResolvedValueOnce(APPLIED);
    openFinder({ ...(await finderActions()), onApply });
    await startSearch();

    await screen.findByText(SUMMARY);
    const table = screen.getByRole("table", { name: "Ranked seeds" });
    expect(
      within(table)
        .getAllByRole("rowheader")
        .map((cell) => cell.textContent),
    ).toStrictEqual(["10500", "12000"]);
    const row = within(table).getByRole("row", { name: /^10500/u });
    fireEvent.click(within(row).getByText("1 match"));
    expect(within(row).getByText("notable 4 → Double Damage")).toBeDefined();
    expect(within(row).getByText("Allocated")).toBeDefined();
    expect(within(row).getByText(DOUBLE_DAMAGE)).toBeDefined();

    const socketJewel = screen.getByRole("checkbox", { name: "Socket Jewel" });
    expect(socketJewel).toHaveProperty("checked", false);
    fireEvent.click(socketJewel);
    const apply = within(row).getByRole("button", { name: "Apply Seed" });
    fireEvent.click(apply);
    const error = await screen.findByRole("alert");
    expect(error.textContent).toBe("Cannot apply this seed.");
    expect(onApply).toHaveBeenLastCalledWith({
      conqueror: "Kaom",
      devotion_variants: [1, 1],
      jewel_type: 2,
      seed: 10_500,
      socket_jewel: true,
      socket_node_id: 8,
    });
    fireEvent.click(apply);
    await vi.waitFor(() => {
      expect(screen.queryByRole("dialog", { name: DIALOG })).toBeNull();
    });
  });

  it.each(["close", "switch"])("discards a pending response after %s", async (reason) => {
    const actions = await finderActions();
    const pending = createDeferred<TimelessSeedSearchResult>();
    const wrapped = {
      ...actions,
      findTimelessSeeds: vi.fn<IpcClient["findTimelessSeeds"]>().mockReturnValue(pending.promise),
    };
    const view = openFinder(wrapped);
    await startSearch();
    expect(button("Searching…")).toBeDefined();
    if (reason === "close") {
      fireEvent.click(button("Close"));
    } else {
      view.rerender(<TimelessFinderButton actions={wrapped} buildScope="second" game="poe1" />);
    }
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(button(OPEN));
    await act(async () => {
      pending.resolve(
        await actions.findTimelessSeeds({
          allocated_only: false,
          conqueror: "Kaom",
          fallback_filters: [],
          filters: [
            { min_weight: 0, mod_id: "karui_notable_double_damage", second_weight: 1, weight: 1 },
          ],
          jewel_type: 2,
          node_distance: 0,
          protected_nodes: [],
          socket_node_id: 8,
          unweighted_desired_ids: [],
        }),
      );
    });
    expect(screen.queryByRole("table")).toBeNull();
    await screen.findByRole("button", { name: /Cult of Blood/u });
  });

  it("discards an out-of-order catalog response when switching jewel types", async () => {
    const actions = await finderActions();
    const lethalCatalog = createDeferred<TimelessFinderCatalog>();
    const brutalCatalog = createDeferred<TimelessFinderCatalog>();
    const load = vi
      .fn<IpcClient["timelessFinderCatalog"]>()
      .mockResolvedValueOnce(await actions.timelessFinderCatalog(1))
      .mockReturnValueOnce(lethalCatalog.promise)
      .mockReturnValueOnce(brutalCatalog.promise);
    openFinder({ ...actions, timelessFinderCatalog: load });

    await screen.findByRole("option", { name: "Lethal Pride" });
    change("Jewel Type", "2");
    change("Jewel Type", "3");

    await act(async () => {
      brutalCatalog.resolve(await actions.timelessFinderCatalog(3));
    });
    expect(screen.getByRole("option", { name: "Asenath (Dance with Death)" })).toHaveProperty(
      "selected",
      true,
    );
    expect(button(/\+20 to Dexterity/u)).toBeDefined();

    await act(async () => {
      lethalCatalog.resolve(await actions.timelessFinderCatalog(2));
    });
    expect(screen.getByRole("option", { name: "Asenath (Dance with Death)" })).toHaveProperty(
      "selected",
      true,
    );
    expect(screen.queryByRole("button", { name: DOUBLE_DAMAGE })).toBeNull();
  });

  it("hides the finder in PoE 2", async () => {
    const actions = await finderActions();
    render(<TimelessFinderButton actions={actions} buildScope="poe2" game="poe2" />);
    expect(screen.queryByRole("button", { name: OPEN })).toBeNull();
  });
});
