// DOM nodes and patterns are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { fireEvent, render, screen } from "@testing-library/react";
import { DEFAULT_TIMELESS_FINDER } from "../../../backend/build-files/view-state";
import type { IpcClient } from "../../../backend/types";
import type { TimelessFinderActions } from "./TimelessFinderButton";
import { TimelessFinderButton } from "./TimelessFinderButton";
import { createElement } from "react";
import { createMockClient } from "../../../backend/mock-backend";
import { vi } from "vitest";

const APPLIED = undefined;
const OPEN = "Find Timeless Jewel";
const DOUBLE_DAMAGE = "karui_notable_double_damage";

/** A mock client with a loaded `PoE` 1 build. */
async function finderMock(): Promise<IpcClient> {
  const mock = createMockClient();
  await mock.loadGameData("poe1", "/data");
  await mock.importBuild("<PathOfBuilding/>", "new");
  return mock;
}

/** Opens the finder with the mock catalog and the given search and fallback actions. */
async function openFinder(
  search: IpcClient["findTimelessSeeds"],
  weights?: IpcClient["timelessFallbackWeights"],
): Promise<void> {
  const mock = await finderMock();
  const actions: TimelessFinderActions = {
    findTimelessSeeds: search,
    onApply: vi.fn<TimelessFinderActions["onApply"]>().mockResolvedValue(APPLIED),
    onSave: vi.fn<TimelessFinderActions["onSave"]>(),
    saved: DEFAULT_TIMELESS_FINDER,
    timelessFallbackWeights: weights ?? mock.timelessFallbackWeights,
    timelessFinderCatalog: mock.timelessFinderCatalog,
  };
  render(createElement(TimelessFinderButton, { actions, buildScope: "first", game: "poe1" }));
  fireEvent.click(screen.getByRole("button", { name: OPEN }));
  await screen.findByRole("option", { name: "Lethal Pride" });
}

function change(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

function button(name: string | RegExp): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", { name });
}

function desired(): HTMLTextAreaElement {
  return screen.getByLabelText<HTMLTextAreaElement>("Desired Nodes");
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
  change("Jewel Type:", "2");
  await screen.findByRole("option", { name: "Double Damage" });
}

async function startSearch(): Promise<void> {
  await selectLethalPride();
  change("Search for Node:", DOUBLE_DAMAGE);
  fireEvent.click(button("Search"));
}

function openFinderWith(actions: TimelessFinderActions): ReturnType<typeof render> {
  const view = render(
    createElement(TimelessFinderButton, { actions, buildScope: "first", game: "poe1" }),
  );
  fireEvent.click(button(OPEN));
  return view;
}

export {
  DOUBLE_DAMAGE,
  OPEN,
  button,
  change,
  desired,
  finderActions,
  finderMock,
  openFinder,
  openFinderWith,
  selectLethalPride,
  startSearch,
};
