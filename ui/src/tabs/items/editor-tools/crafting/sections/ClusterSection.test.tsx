// Null payloads mirror Rust Option<T>.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ClusterSection } from "./ClusterSection";
import type { ItemClusterState } from "../../../../../backend/types";

const MEDIUM: ItemClusterState = {
  max_passives: 6,
  min_passives: 4,
  passive_count: 5,
  skill_id: "area",
  skills: [
    { id: "area", name: "Area Damage" },
    { id: "aura", name: "Aura Effect" },
  ],
};

const NO_SKILL: ItemClusterState = { ...MEDIUM, skill_id: null };

describe(ClusterSection, () => {
  it("changes the skill and the number of added passives", () => {
    const onPatch = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    render(<ClusterSection cluster={MEDIUM} disabled={false} onPatch={onPatch} />);
    const count = screen.getByLabelText<HTMLSelectElement>("Added passives");

    expect(count.textContent).toBe("456");

    fireEvent.change(screen.getByLabelText("Enchantment skill"), { target: { value: "aura" } });
    fireEvent.change(count, { target: { value: "6" } });

    expect(onPatch).toHaveBeenNthCalledWith(1, { cluster: { passive_count: 5, skill_id: "aura" } });
    expect(onPatch).toHaveBeenNthCalledWith(2, { cluster: { passive_count: 6, skill_id: "area" } });
  });

  it("asks for a skill before the number of passives", () => {
    render(
      <ClusterSection
        cluster={NO_SKILL}
        disabled={false}
        onPatch={vi.fn<() => Promise<boolean>>()}
      />,
    );

    expect(screen.getByLabelText<HTMLSelectElement>("Enchantment skill").value).toBe("");
    expect(screen.getByLabelText<HTMLSelectElement>("Added passives").disabled).toBe(true);
  });
});
