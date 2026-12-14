// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { change, finderMock, openFinder } from "../finder-test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import type { IpcClient } from "../../../../backend/types";

function fallbackList(): HTMLTextAreaElement {
  fireEvent.click(screen.getByRole("button", { name: "Fallback Nodes" }));
  return screen.getByLabelText<HTMLTextAreaElement>("Fallback Nodes");
}

describe("timeless finder fallback weights", () => {
  it("lists the power stats and replaces the Fallback Nodes list with the weights of one", async () => {
    const mock = await finderMock();
    const weights = vi
      .fn<IpcClient["timelessFallbackWeights"]>()
      .mockImplementation(mock.timelessFallbackWeights);
    const search = vi
      .fn<IpcClient["findTimelessSeeds"]>()
      .mockImplementation(mock.findTimelessSeeds);
    await openFinder(search, weights);

    change("Jewel Type:", "2");
    await screen.findByRole("option", { name: "Sort by Full DPS" });
    expect(screen.queryByRole("option", { name: "Sort by Offence/Defence" })).toBeNull();
    fireEvent.change(fallbackList(), { target: { value: "karui_notable_attack_speed, 1, 0, 0" } });
    change("Fallback Weight Mode:", "Str");
    fireEvent.click(screen.getByRole("button", { name: "Generate" }));

    await vi.waitFor(() => {
      expect(fallbackList().value).toBe("karui_notable_strength, 10, 0, 0");
    });
    expect(weights).toHaveBeenCalledWith({ jewel_type: 2, stat: "Str" });
    fireEvent.click(screen.getByRole("button", { name: "Search" }));
    expect(search).toHaveBeenCalledWith(
      expect.objectContaining({
        fallback_filters: [
          { min_weight: 0, mod_id: "karui_notable_strength", second_weight: 0, weight: 10 },
        ],
        filters: [],
      }),
    );

    // A new jewel type clears the list, as upstream's `updateSearchList("", true)`.
    change("Jewel Type:", "3");
    await screen.findByRole("option", { name: "Movement Speed" });
    expect(fallbackList().value).toBe("");
  });

  it("shows the error of a failed generation", async () => {
    const weights = vi
      .fn<IpcClient["timelessFallbackWeights"]>()
      .mockRejectedValue(new Error("calculation failed"));
    await openFinder(vi.fn<IpcClient["findTimelessSeeds"]>(), weights);
    change("Jewel Type:", "4");
    fireEvent.click(await screen.findByRole("button", { name: "Generate" }));

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("calculation failed");
  });
});
