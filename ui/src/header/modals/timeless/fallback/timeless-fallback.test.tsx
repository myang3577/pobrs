// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { change, finderMock, openFinder } from "../finder-test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import type { IpcClient } from "../../../../backend/types";

/** Opens the finder with Lethal Pride and generates the Strength weights. */
async function generateStrength(search: IpcClient["findTimelessSeeds"]): Promise<HTMLElement> {
  const mock = await finderMock();
  await openFinder(search, mock.timelessFallbackWeights);
  change("Jewel Type", "2");
  await screen.findByLabelText("Fallback Weight Mode");
  change("Fallback Weight Mode", "Str");
  fireEvent.click(screen.getByRole("button", { name: "Generate" }));
  return screen.findByLabelText("Fallback weight for Strength");
}

describe("timeless finder fallback weights", () => {
  it("lists the power stats and generates the weights of one", async () => {
    const mock = await finderMock();
    const weights = vi
      .fn<IpcClient["timelessFallbackWeights"]>()
      .mockImplementation(mock.timelessFallbackWeights);
    await openFinder(vi.fn<IpcClient["findTimelessSeeds"]>(), weights);

    // Glorious Vanity rolls its stats, so it has no fallback weights.
    expect(screen.queryByLabelText("Fallback Weight Mode")).toBeNull();
    change("Jewel Type", "2");
    await screen.findByRole("option", { name: "Sort by Full DPS" });
    expect(screen.queryByRole("option", { name: "Sort by Offence/Defence" })).toBeNull();
    change("Fallback Weight Mode", "Str");
    fireEvent.click(screen.getByRole("button", { name: "Generate" }));

    const weight = await screen.findByLabelText("Fallback weight for Strength");
    expect(weights).toHaveBeenCalledWith({ jewel_type: 2, stat: "Str" });
    expect(weight).toHaveProperty("value", "10");
  });

  it("searches with the edited weights of the jewel type", async () => {
    const mock = await finderMock();
    const search = vi
      .fn<IpcClient["findTimelessSeeds"]>()
      .mockImplementation(mock.findTimelessSeeds);
    const weight = await generateStrength(search);
    fireEvent.change(weight, { target: { value: "-2.5" } });
    fireEvent.click(screen.getByRole("button", { name: "Search Seeds" }));
    expect(search).toHaveBeenCalledWith(
      expect.objectContaining({
        fallback_filters: [{ min_count: 0, mod_id: "karui_notable_strength", weight: -2.5 }],
        filters: [],
      }),
    );

    // The list belongs to its jewel type.
    change("Jewel Type", "3");
    await screen.findByRole("option", { name: "Sort by Full DPS" });
    expect(screen.queryByRole("list", { name: "Fallback Nodes" })).toBeNull();
    change("Jewel Type", "2");
    fireEvent.click(await screen.findByRole("button", { name: "Remove fallback Strength" }));
    expect(screen.queryByRole("list", { name: "Fallback Nodes" })).toBeNull();
  });

  it("shows the error of a failed generation", async () => {
    const weights = vi
      .fn<IpcClient["timelessFallbackWeights"]>()
      .mockRejectedValue(new Error("calculation failed"));
    await openFinder(vi.fn<IpcClient["findTimelessSeeds"]>(), weights);
    change("Jewel Type", "4");
    fireEvent.click(await screen.findByRole("button", { name: "Generate" }));

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("calculation failed");
  });
});
