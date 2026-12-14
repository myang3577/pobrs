// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, vitest/max-expects */

/* oxlint-disable react-perf/jsx-no-new-object-as-prop, vitest/no-conditional-in-test */

import {
  DOUBLE_DAMAGE,
  OPEN,
  button,
  change,
  desired,
  finderActions,
  openFinderWith,
  selectLethalPride,
  startSearch,
} from "./finder-test-support";
import type {
  IpcClient,
  TimelessFinderCatalog,
  TimelessSeedSearchResult,
} from "../../../backend/types";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { TimelessFinderButton } from "./TimelessFinderButton";
import { createDeferred } from "../../../testing/test-support";

const SUMMARY = "Scanned 4 seeds · 2 matches (showing top 2)";
const DIALOG = "Find a Timeless Jewel";

describe("find a Timeless Jewel", () => {
  it("lays out the controls of upstream", async () => {
    openFinderWith(await finderActions());
    const dialog = await screen.findByRole("dialog", { name: DIALOG });
    await screen.findByRole("option", { name: "Lethal Pride" });
    const labels = [...dialog.querySelectorAll(".timeless-settings label")].map(
      (label) => label.textContent,
    );
    expect(labels).toStrictEqual([
      "Jewel Type:",
      "Conqueror:",
      "Jewel Socket:",
      "Filter Nodes:",
      "Socket Jewel:",
      "Primary Node Weight:",
      "Secondary Node Weight:",
      "Minimum Node Weight:",
      "Search for Node:",
      "Fallback Weight Mode:",
      "Total Minimum Weight:",
    ]);
    const buttons = within(dialog)
      .getAllByRole("button")
      .map((element) => element.textContent);
    expect(buttons).toStrictEqual([
      "Generate",
      "Desired Nodes",
      "Fallback Nodes",
      "Search",
      "Reset",
      "Cancel",
    ]);
    const [first] = within(screen.getByLabelText("Search for Node:")).getAllByRole("option");
    expect(first?.textContent).toBe("...");
  });

  it("loads the catalog, changes conquerors, and marks missing tables", async () => {
    const actions = await finderActions();
    const first = createDeferred<TimelessFinderCatalog>();
    const load = vi
      .fn<IpcClient["timelessFinderCatalog"]>()
      .mockImplementation(actions.timelessFinderCatalog)
      .mockReturnValueOnce(first.promise);
    openFinderWith({ ...actions, timelessFinderCatalog: load });

    expect(screen.getByRole("status").textContent).toContain("Loading jewel catalog");
    expect(button("Search").disabled).toBe(true);
    await act(async () => {
      first.resolve(await actions.timelessFinderCatalog(1));
    });
    expect(screen.getByRole("option", { name: /Doryani/u })).toHaveProperty("selected", true);
    expect(screen.getByRole("option", { name: "Cult of Blood" })).toBeInstanceOf(HTMLElement);
    expect(
      screen.getByRole("option", { name: /unallocated · 1\/1 notables allocated/u }),
    ).toBeInstanceOf(HTMLElement);

    await selectLethalPride();
    expect(screen.getByRole("option", { name: "Kaom (Strength of Blood)" })).toHaveProperty(
      "selected",
      true,
    );
    expect(screen.queryByRole("option", { name: "Cult of Blood" })).toBeNull();
    expect(load.mock.calls).toStrictEqual([[1], [2]]);

    change("Jewel Type:", "6");
    await screen.findByText("Lookup table missing for Heroic Tragedy.");
    expect(button("Search").disabled).toBe(true);
  });

  it("adds a row with the slider weights, edits it with the sliders, and searches the list", async () => {
    const actions = await finderActions();
    const search = vi
      .fn<IpcClient["findTimelessSeeds"]>()
      .mockImplementation(actions.findTimelessSeeds);
    openFinderWith({ ...actions, findTimelessSeeds: search });
    await selectLethalPride();
    expect(button("Search").disabled).toBe(true);

    change("Primary Node Weight:", "2.5");
    change("Search for Node:", DOUBLE_DAMAGE);
    expect(desired().value).toBe(`${DOUBLE_DAMAGE}, 2.5, 0, 0`);
    // Lethal Pride passives have one stat.
    expect(screen.getByLabelText("Secondary Node Weight:")).toHaveProperty("disabled", true);
    change("Minimum Node Weight:", "500");
    expect(desired().value).toBe(`${DOUBLE_DAMAGE}, 2.5, 0, required`);
    change("Search for Node:", "karui_notable_strength");
    expect(desired().value).toBe(
      `${DOUBLE_DAMAGE}, 2.5, 0, required\nkarui_notable_strength, 2.5, 0, required`,
    );
    // Selecting a passive of the list reads its row.
    fireEvent.change(desired(), { target: { value: `${DOUBLE_DAMAGE}, 4, 0, 10` } });
    change("Search for Node:", DOUBLE_DAMAGE);
    expect(screen.getByLabelText("Primary Node Weight:")).toHaveProperty("value", "4");
    expect(screen.getByLabelText("Minimum Node Weight:")).toHaveProperty("value", "10");

    change("Conqueror:", "Rakiata");
    fireEvent.click(screen.getByRole("checkbox", { name: "Filter Nodes:" }));
    change("Total Minimum Weight:", "3x");
    expect(screen.getByLabelText("Total Minimum Weight:")).toHaveProperty("value", "3");
    fireEvent.click(button("Search"));
    expect(search).toHaveBeenCalledExactlyOnceWith({
      allocated_only: true,
      conqueror: "Rakiata",
      fallback_filters: [],
      filters: [{ min_weight: 10, mod_id: DOUBLE_DAMAGE, second_weight: 0, weight: 4 }],
      jewel_type: 2,
      node_distance: 0,
      protected_nodes: [],
      socket_node_id: 8,
      total_minimum_weight: 3,
      unweighted_desired_ids: [],
    });
    await screen.findByText(/Scanned 4 seeds/u);
  });

  it.each(["close", "switch"])("discards a pending response after %s", async (reason) => {
    const actions = await finderActions();
    const pending = createDeferred<TimelessSeedSearchResult>();
    const wrapped = {
      ...actions,
      findTimelessSeeds: vi.fn<IpcClient["findTimelessSeeds"]>().mockReturnValue(pending.promise),
    };
    const view = openFinderWith(wrapped);
    await startSearch();
    expect(button("Search").disabled).toBe(true);
    if (reason === "close") {
      fireEvent.click(button("Cancel"));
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
          filters: [{ min_weight: 0, mod_id: DOUBLE_DAMAGE, second_weight: 1, weight: 1 }],
          jewel_type: 2,
          node_distance: 0,
          protected_nodes: [],
          socket_node_id: 8,
          unweighted_desired_ids: [],
        }),
      );
    });
    expect(screen.queryByText(SUMMARY)).toBeNull();
    await screen.findByRole("option", { name: "Cult of Blood" });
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
    openFinderWith({ ...actions, timelessFinderCatalog: load });

    await screen.findByRole("option", { name: "Lethal Pride" });
    change("Jewel Type:", "2");
    change("Jewel Type:", "3");

    await act(async () => {
      brutalCatalog.resolve(await actions.timelessFinderCatalog(3));
    });
    expect(screen.getByRole("option", { name: "Asenath (Dance with Death)" })).toHaveProperty(
      "selected",
      true,
    );
    expect(screen.getByRole("option", { name: "Movement Speed" })).toBeInstanceOf(HTMLElement);

    await act(async () => {
      lethalCatalog.resolve(await actions.timelessFinderCatalog(2));
    });
    expect(screen.getByRole("option", { name: "Asenath (Dance with Death)" })).toHaveProperty(
      "selected",
      true,
    );
    expect(screen.queryByRole("option", { name: "Double Damage" })).toBeNull();
  });

  it("hides the finder in PoE 2", async () => {
    const actions = await finderActions();
    render(<TimelessFinderButton actions={actions} buildScope="poe2" game="poe2" />);
    expect(screen.queryByRole("button", { name: OPEN })).toBeNull();
  });
});
