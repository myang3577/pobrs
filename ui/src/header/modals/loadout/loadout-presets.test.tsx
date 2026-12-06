// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { BuildView, LoadoutSelection } from "../../../backend/types";
import { POE1_XML, evaluatedBuild } from "../../../testing/test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { LoadoutModal } from "./LoadoutModal";

type Apply = (selection: LoadoutSelection) => Promise<boolean>;

function withBuildName(build: BuildView, activeBuildName: string | null): BuildView {
  return { ...build, active_build_name: activeBuildName };
}

function parseStored(key: string): unknown {
  const raw = localStorage.getItem(key);
  if (raw === null) {
    return null;
  }
  return JSON.parse(raw);
}

function seedPresets(key: string, entries: readonly unknown[]): void {
  localStorage.setItem(key, JSON.stringify(entries));
}

function renderLoadout(build: BuildView): {
  readonly rerenderBuild: (next: BuildView) => void;
} {
  const onApply = vi.fn<Apply>().mockResolvedValue(true);
  const onClose = vi.fn<() => void>();
  const view = render(<LoadoutModal build={build} onApply={onApply} onClose={onClose} />);
  return {
    rerenderBuild: (next) => {
      view.rerender(<LoadoutModal build={next} onApply={onApply} onClose={onClose} />);
    },
  };
}

afterEach(() => {
  localStorage.clear();
});

describe("loadout preset legacy migration", () => {
  it("migrates legacy named build presets and isolates legacy Untitled", async () => {
    const base = await evaluatedBuild(POE1_XML);
    const legacyNamedKey = "pobrs.loadoutPresets.poe1.Mapping";
    const newNamedKey = "pobrs.loadoutPresets.poe1.saved.Mapping";
    const legacyUntitledKey = "pobrs.loadoutPresets.poe1.Untitled";
    const expectedMigrated = [
      { config_set: 2, item_set: 1, name: "LegacyMap", skill_set: 1, tree_spec: 1 },
    ];

    seedPresets(legacyNamedKey, [...expectedMigrated, { broken: true }]);
    seedPresets(legacyUntitledKey, [
      { config_set: 1, item_set: 2, name: "LegacyUntitled", skill_set: 1, tree_spec: 1 },
    ]);

    const { rerenderBuild } = renderLoadout(withBuildName(base, "Mapping"));
    expect({
      legacyRemoved: localStorage.getItem(legacyNamedKey),
      migratedStored: parseStored(newNamedKey),
      visible: screen.queryByText("LegacyMap") !== null,
    }).toStrictEqual({
      legacyRemoved: null,
      migratedStored: expectedMigrated,
      visible: true,
    });

    // Legacy Untitled stays isolated from both saved "Untitled" and unsaved builds.
    rerenderBuild(withBuildName(base, "Untitled"));
    const shownOnSavedUntitled = screen.queryByText("LegacyUntitled") !== null;
    rerenderBuild(base);
    expect({
      legacyUntitledKept: localStorage.getItem(legacyUntitledKey) !== null,
      shownOnSavedUntitled,
      shownOnUnsaved: screen.queryByText("LegacyUntitled") !== null,
    }).toStrictEqual({
      legacyUntitledKept: true,
      shownOnSavedUntitled: false,
      shownOnUnsaved: false,
    });
  });

  it("keeps explicit empty new key without resurrecting legacy presets", async () => {
    const base = await evaluatedBuild(POE1_XML);
    const legacyNamedKey = "pobrs.loadoutPresets.poe1.Mapping";
    const newNamedKey = "pobrs.loadoutPresets.poe1.saved.Mapping";
    localStorage.setItem(
      legacyNamedKey,
      JSON.stringify([{ config_set: 2, item_set: 1, name: "Old", skill_set: 1, tree_spec: 1 }]),
    );
    localStorage.setItem(newNamedKey, JSON.stringify([]));

    render(
      <LoadoutModal
        build={withBuildName(base, "Mapping")}
        onApply={vi.fn<Apply>()}
        onClose={vi.fn<() => void>()}
      />,
    );
    expect(screen.queryByText("Old")).toBeNull();
  });

  it("skips legacy migration for build names that overlap the current namespace", async () => {
    const base = await evaluatedBuild(POE1_XML);
    const unsavedKey = "pobrs.loadoutPresets.poe1.unsaved";
    const savedMappingKey = "pobrs.loadoutPresets.poe1.saved.Mapping";
    const unsavedPresets = [
      { config_set: 1, item_set: 1, name: "UnsavedPreset", skill_set: 1, tree_spec: 1 },
    ];
    const mappingPresets = [
      { config_set: 2, item_set: 1, name: "MappingPreset", skill_set: 1, tree_spec: 1 },
    ];
    seedPresets(unsavedKey, unsavedPresets);
    seedPresets(savedMappingKey, mappingPresets);

    const { rerenderBuild } = renderLoadout(withBuildName(base, "unsaved"));
    expect({
      stolenUnsaved: screen.queryByText("UnsavedPreset") !== null,
      unsavedKeyPreserved: parseStored(unsavedKey),
    }).toStrictEqual({
      stolenUnsaved: false,
      unsavedKeyPreserved: unsavedPresets,
    });

    rerenderBuild(withBuildName(base, "saved.Mapping"));
    expect({
      savedMappingPreserved: parseStored(savedMappingKey),
      stolenMapping: screen.queryByText("MappingPreset") !== null,
    }).toStrictEqual({
      savedMappingPreserved: mappingPresets,
      stolenMapping: false,
    });
  });
});
