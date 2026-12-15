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

const LARGE: ItemClusterState = {
  ...MEDIUM,
  max_passives: 12,
  min_passives: 8,
  passive_count: 8,
};

const MEDIUM_SIX: ItemClusterState = { ...MEDIUM, passive_count: 6 };

const NO_SKILL: ItemClusterState = { ...MEDIUM, skill_id: null };

function renderCluster(cluster: ItemClusterState = MEDIUM): {
  readonly count: HTMLInputElement;
  readonly onPatch: ReturnType<typeof vi.fn<() => Promise<boolean>>>;
  readonly rerender: (next: ItemClusterState) => void;
} {
  const onPatch = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  const view = render(<ClusterSection cluster={cluster} disabled={false} onPatch={onPatch} />);
  const count = screen.getByLabelText<HTMLInputElement>("Added Passives");
  return {
    count,
    onPatch,
    rerender: (next) => {
      view.rerender(<ClusterSection cluster={next} disabled={false} onPatch={onPatch} />);
    },
  };
}

describe(ClusterSection, () => {
  it("changes the skill and commits the Added Passives: slider on release", () => {
    const { count, onPatch } = renderCluster();

    expect([count.type, count.min, count.max, count.value]).toStrictEqual(["range", "4", "6", "5"]);
    expect(screen.getByText("Added Passives:")).toBeDefined();

    fireEvent.change(screen.getByLabelText("Cluster jewel skill"), { target: { value: "aura" } });
    fireEvent.change(count, { target: { value: "6" } });
    fireEvent.pointerUp(count);

    expect(onPatch).toHaveBeenNthCalledWith(1, { cluster: { passive_count: 5, skill_id: "aura" } });
    expect(onPatch).toHaveBeenNthCalledWith(2, { cluster: { passive_count: 6, skill_id: "area" } });
  });

  it("drafts slider changes during drag and sends one patch on pointerUp", () => {
    const { count, onPatch } = renderCluster(LARGE);

    fireEvent.change(count, { target: { value: "9" } });
    fireEvent.change(count, { target: { value: "10" } });
    fireEvent.change(count, { target: { value: "12" } });

    expect(count.value).toBe("12");
    expect(onPatch).not.toHaveBeenCalled();

    fireEvent.pointerUp(count);

    expect(onPatch).toHaveBeenCalledExactlyOnceWith({
      cluster: { passive_count: 12, skill_id: "area" },
    });
  });

  it("commits on keyUp and blur", () => {
    const { count, onPatch } = renderCluster();

    fireEvent.change(count, { target: { value: "6" } });
    fireEvent.keyUp(count);
    fireEvent.change(count, { target: { value: "4" } });
    fireEvent.blur(count);

    expect(onPatch.mock.calls).toStrictEqual([
      [{ cluster: { passive_count: 6, skill_id: "area" } }],
      [{ cluster: { passive_count: 4, skill_id: "area" } }],
    ]);
  });

  it("skips unchanged drafts on release", () => {
    const { count, onPatch } = renderCluster();

    fireEvent.change(count, { target: { value: "6" } });
    fireEvent.change(count, { target: { value: "5" } });
    fireEvent.pointerUp(count);

    expect(onPatch).not.toHaveBeenCalled();
  });

  it("syncs the draft slider value when the saved passive count changes", () => {
    const { count, rerender } = renderCluster();

    fireEvent.change(count, { target: { value: "6" } });
    rerender(MEDIUM_SIX);
    rerender(MEDIUM);

    expect(count.value).toBe("5");
  });

  it("asks for a skill before the number of passives", () => {
    const { count } = renderCluster(NO_SKILL);

    expect(screen.getByLabelText<HTMLSelectElement>("Cluster jewel skill").value).toBe("");
    expect(count.disabled).toBe(true);
  });
});
