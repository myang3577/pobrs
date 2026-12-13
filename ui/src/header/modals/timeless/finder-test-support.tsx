// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { fireEvent, render, screen } from "@testing-library/react";
import { DEFAULT_TIMELESS_FINDER } from "../../../backend/build-files/view-state";
import type { IpcClient } from "../../../backend/types";
import type { TimelessFinderActions } from "./TimelessFinderButton";
import { TimelessFinderButton } from "./TimelessFinderButton";
import { createMockClient } from "../../../backend/mock-backend";
import { vi } from "vitest";

const APPLIED = undefined;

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
  render(<TimelessFinderButton actions={actions} buildScope="first" game="poe1" />);
  fireEvent.click(screen.getByRole("button", { name: "Find Timeless Jewel" }));
  await screen.findByRole("option", { name: "Lethal Pride" });
}

function change(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

export { change, finderMock, openFinder };
