// Test bodies read as one sequence of async loader and keyboard regression steps.
/* oxlint-disable eslint/max-statements, react-perf/jsx-no-new-object-as-prop */

// DOM helpers and mock callbacks mirror Testing Library and Rust null payloads.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

// Null sockets and multiple step assertions mirror the crafter contract.
/* oxlint-disable unicorn/no-null, vitest/max-expects */

import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  mockClusterJewelAffixes,
  mockClusterJewelCatalog,
} from "../../../backend/mock-build/items/cluster";
import { AddPoolItemForm } from "../pool/AddPoolItemForm";
import type { ClusterCrafterHandlers } from "./ClusterJewelLauncher";
import { ClusterJewelModal } from "./ClusterJewelModal";
import type { ComponentProps } from "react";
import { createDeferred } from "../../../testing/test-support";

type ModalProps = ComponentProps<typeof ClusterJewelModal>;
type AffixPool = Awaited<ReturnType<ModalProps["clusterJewelAffixes"]>>;
type Catalog = Awaited<ReturnType<ModalProps["clusterJewelCatalog"]>>;

const DEMO_SOCKETS: ModalProps["jewelSockets"] = [
  { item_id: null, item_title: null, node_id: 2491, node_name: "Large Jewel Socket" },
];

const NO_ERROR: string | undefined = undefined;

type CraftFn = ClusterCrafterHandlers["handleCraftClusterJewel"];

async function resolvePool(
  deferred: ReturnType<typeof createDeferred<AffixPool>>,
  baseName: string,
  skillId: string,
): Promise<void> {
  await act(async () => {
    deferred.resolve(mockClusterJewelAffixes("poe1", baseName, skillId));
    await Promise.resolve();
  });
}

describe("cluster jewel modal async gating and form isolation", () => {
  it("gates pickers and submit across pending, out-of-order, and failed pool responses", async () => {
    const initialPool = createDeferred<AffixPool>();
    const mediumPool = createDeferred<AffixPool>();
    const smallPool = createDeferred<AffixPool>();
    const failedPool = createDeferred<AffixPool>();

    const fetchAffixes = vi
      .fn<ModalProps["clusterJewelAffixes"]>()
      .mockReturnValueOnce(initialPool.promise)
      .mockReturnValueOnce(mediumPool.promise)
      .mockReturnValueOnce(smallPool.promise)
      .mockReturnValueOnce(failedPool.promise);
    const fetchCatalog = vi
      .fn<() => Promise<Catalog>>()
      .mockResolvedValue(mockClusterJewelCatalog("poe1"));
    const onCraft = vi.fn<CraftFn>().mockResolvedValue(NO_ERROR);

    render(
      <ClusterJewelModal
        clusterJewelCatalog={fetchCatalog}
        clusterJewelAffixes={fetchAffixes}
        jewelSockets={DEMO_SOCKETS}
        onCraft={onCraft}
        onClose={vi.fn<() => void>()}
      />,
    );
    const dialog = screen.getByRole("dialog", { name: "Craft Cluster Jewel" });
    const sizeSelect = await within(dialog).findByLabelText("Cluster jewel size");
    const submitBtn = within(dialog).getByRole<HTMLButtonElement>("button", {
      name: "Craft Cluster Jewel",
    });
    const extraBtn = within(dialog).getByRole<HTMLButtonElement>("button", {
      name: /Small-passive affixes/u,
    });
    expect([submitBtn.disabled, extraBtn.disabled]).toStrictEqual([true, true]);

    await resolvePool(initialPool, "Large Cluster Jewel", "affliction_bow_damage");
    expect([submitBtn.disabled, extraBtn.disabled]).toStrictEqual([false, false]);

    fireEvent.change(sizeSelect, { target: { value: "Medium Cluster Jewel" } });
    expect(submitBtn.disabled).toBe(true);
    expect(within(dialog).queryByRole("list", { name: "Cluster jewel notables" })).toBeNull();

    fireEvent.change(sizeSelect, { target: { value: "Small Cluster Jewel" } });
    await resolvePool(smallPool, "Small Cluster Jewel", "affliction_armour");
    expect(submitBtn.disabled).toBe(false);
    expect(
      within(dialog).getByRole("list", { name: "Cluster jewel notables" }).textContent,
    ).toMatch(/Enduring Composure/u);

    await resolvePool(mediumPool, "Medium Cluster Jewel", "affliction_area_damage");
    expect(
      within(dialog).getByRole("list", { name: "Cluster jewel notables" }).textContent,
    ).toMatch(/Enduring Composure/u);

    fireEvent.change(within(dialog).getByLabelText("Enchantment skill"), {
      target: { value: "affliction_maximum_life" },
    });
    expect(submitBtn.disabled).toBe(true);
    await act(async () => {
      failedPool.reject(new Error("cluster pool failed"));
      await Promise.resolve();
    });
    expect(within(dialog).getByRole("alert").textContent).toContain("cluster pool failed");
    expect([submitBtn.disabled, extraBtn.disabled]).toStrictEqual([true, true]);
  });

  it("does not submit an in-progress AddPoolItemForm draft on Enter in the cluster modal", async () => {
    const onAddItem = vi.fn<(rawText: string) => Promise<boolean>>().mockResolvedValue(true);
    const crafter = {
      clusterJewelAffixes: vi
        .fn<ModalProps["clusterJewelAffixes"]>()
        .mockImplementation(async (baseName, skillId) =>
          mockClusterJewelAffixes("poe1", baseName, skillId),
        ),
      clusterJewelCatalog: vi
        .fn<() => Promise<Catalog>>()
        .mockResolvedValue(mockClusterJewelCatalog("poe1")),
      handleCraftClusterJewel: vi.fn<CraftFn>().mockResolvedValue(NO_ERROR),
    };

    render(
      <AddPoolItemForm
        clusterCrafter={crafter}
        disabled={false}
        game="poe1"
        jewelSockets={DEMO_SOCKETS}
        loaded
        onAddItem={onAddItem}
      />,
    );

    const poolInput = screen.getByLabelText<HTMLTextAreaElement>("Pool item text");
    fireEvent.change(poolInput, {
      target: { value: "Rarity: RARE\nDraft Ring\nSteel Ring\n+20 to Strength" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Craft Cluster Jewel" }));

    const dialog = screen.getByRole("dialog", { name: "Craft Cluster Jewel" });
    const nameInput = await within(dialog).findByLabelText<HTMLInputElement>("Cluster jewel name");
    expect(nameInput.form).toBeNull();

    fireEvent.change(nameInput, { target: { value: "Dusk Shard" } });
    fireEvent.keyDown(nameInput, { key: "Enter" });
    fireEvent.submit(nameInput);

    expect(onAddItem).not.toHaveBeenCalled();
    expect(poolInput.value).toContain("Draft Ring");
  });
});
