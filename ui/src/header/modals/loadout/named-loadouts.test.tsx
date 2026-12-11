// Set IDs read clearer as literals.
/* oxlint-disable unicorn/no-null */

import type { BuildView, LoadoutSelection } from "../../../backend/types";
import { POE1_XML, evaluatedBuild } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { LoadoutModal } from "./LoadoutModal";

const BOSSING = { config_set: 1, item_set: 2, name: "Bossing {2}", skill_set: 1, tree_spec: 2 };
const ACTIVE = { config_set: 1, item_set: 1, name: "Maps {1}", skill_set: 1, tree_spec: 1 };

function renderModal(
  build: BuildView,
): ReturnType<typeof vi.fn<(selection: LoadoutSelection) => Promise<boolean>>> {
  const onApply = vi.fn<(selection: LoadoutSelection) => Promise<boolean>>();
  onApply.mockResolvedValue(true);
  render(<LoadoutModal build={build} onApply={onApply} onClose={vi.fn<() => void>()} />);
  return onApply;
}

describe("named loadouts", () => {
  it("switch to the sets of a loadout and block the active one", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const onApply = renderModal({ ...build, loadouts: [ACTIVE, BOSSING] });
    const active = screen.getByRole<HTMLButtonElement>("button", {
      name: "Switch to loadout Maps {1}",
    });
    expect(active.disabled).toBe(true);

    fireEvent.click(screen.getByRole("button", { name: "Switch to loadout Bossing {2}" }));
    await vi.waitFor(() => {
      expect(onApply.mock.calls).toStrictEqual([
        [{ config_set: null, item_set: 2, skill_set: null, tree_spec: 2 }],
      ]);
    });
  });

  it("say when the build has no loadouts", async () => {
    const build = await evaluatedBuild(POE1_XML);
    renderModal({ ...build, loadouts: [] });
    expect(screen.getByText("No loadouts.")).toBeInstanceOf(HTMLElement);
  });
});
