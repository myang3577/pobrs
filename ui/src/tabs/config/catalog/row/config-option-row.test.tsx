// Option names and values read clearer as literals, and the payloads use null.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, IpcClient, StatDelta } from "../../../../backend/types";
import type { ConfigChoice, ConfigOption } from "../../../../backend/types/config";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ConfigOptionRow } from "./ConfigOptionRow";
import type { VisibleOption } from "../visible-sections";
import { createElement } from "react";
import { createIpcClient } from "../../../../backend/ipc";
import { demoBuild } from "../../../../backend/mock-demo";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
  vi.useRealTimers();
});

const CHECK: ConfigOption = {
  choices: [],
  compare_show_all_excluded: false,
  default: false,
  hide_if_invalid: false,
  id: "12",
  kind: "check",
  label: "Do you have Onslaught?",
  name: "buffOnslaught",
  placeholder: null,
  show_all_excluded: false,
  tooltip: null,
};

const DAMAGE_TYPE: ConfigOption = {
  ...CHECK,
  choices: ["Average", "Physical", "Spell"].map((value) => ({
    boss_damage_type: null,
    label: value,
    tooltip: null,
    value,
  })),
  default: "Average",
  id: "40",
  kind: "list",
  label: "Enemy Damage Type:",
  name: "enemyDamageType",
};

const PRESET: ConfigChoice = {
  boss_damage_type: "Spell",
  label: "Atziri Flameblast",
  tooltip: null,
  value: "Atziri Flameblast",
};

const DELTA: StatDelta = {
  after: 120,
  before: 100,
  delta: 20,
  improved: true,
  line: "+20 Total DPS",
  stat: "TotalDPS",
};

interface RowSetup {
  readonly option?: ConfigOption;
  readonly shown?: string;
  readonly invalid?: boolean;
  readonly build?: Partial<BuildView>;
  readonly bossPreset?: ConfigChoice;
  readonly preview?: IpcClient["previewConfigValue"];
}

function noDeltas(): IpcClient["previewConfigValue"] {
  return vi.fn<IpcClient["previewConfigValue"]>().mockResolvedValue([]);
}

function saved(): () => Promise<boolean> {
  return vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
}

function renderRow(setup: RowSetup = {}): void {
  const option = setup.option ?? CHECK;
  const shown = setup.shown ?? "false";
  const row: VisibleOption = {
    invalid: setup.invalid ?? false,
    option,
    value: { changed: false, placeholder: "", saved: undefined, shown },
  };
  render(
    createElement(ConfigOptionRow, {
      bossPreset: setup.bossPreset,
      build: { ...demoBuild("poe2", true), ...setup.build },
      onChange: saved(),
      onClear: saved(),
      preview: setup.preview ?? noDeltas(),
      row,
    }),
  );
}

function hover(label: string): void {
  const control = screen.getByLabelText(label);
  fireEvent.mouseEnter(control.closest(".config-option") ?? control);
}

describe(ConfigOptionRow, () => {
  it("shows the stat change of toggling a checkbox", async () => {
    const preview = vi.fn<IpcClient["previewConfigValue"]>().mockResolvedValue([DELTA]);
    renderRow({ preview });
    hover("Do you have Onslaught?");
    await expect(screen.findByText("Toggling this option will give you:")).resolves.toBeInstanceOf(
      HTMLElement,
    );
    expect(screen.getByText("+20 Total DPS")).toBeInstanceOf(HTMLElement);
    expect(preview).toHaveBeenCalledWith("12", true);
  });

  it("warns of an invalid option and does not preview it", () => {
    vi.useFakeTimers();
    const preview = vi.fn<IpcClient["previewConfigValue"]>().mockResolvedValue([DELTA]);
    renderRow({ invalid: true, preview, shown: "true" });
    expect(
      screen.getByLabelText("Do you have Onslaught?").closest(".config-option"),
    ).toHaveProperty("dataset.invalid", "true");
    hover("Do you have Onslaught?");
    expect(screen.getByRole("tooltip").textContent).toBe(
      "This config option is conditional with missing source and is invalid.",
    );
    vi.runAllTimers();
    expect(preview).not.toHaveBeenCalled();
  });

  it("names the sources that already grant the conditions of a checkbox", () => {
    renderRow({ build: { config_condition_sources: { "12": ["Fervour", "Rage Thirst"] } } });
    const row = screen.getByLabelText("Do you have Onslaught?").closest(".config-option");
    expect(row).toHaveProperty("dataset.activeSource", "true");
    hover("Do you have Onslaught?");
    expect(screen.getByRole("tooltip").textContent).toContain(
      "Already active from: Fervour, Rage Thirst",
    );
  });

  it("shows the stat change of selecting the pointed entry of a list", async () => {
    const preview = vi.fn<IpcClient["previewConfigValue"]>().mockResolvedValue([DELTA]);
    renderRow({ option: DAMAGE_TYPE, preview, shown: "Average" });
    hover("Enemy Damage Type:");
    fireEvent.click(screen.getByRole("combobox", { name: "Enemy Damage Type:" }));
    fireEvent.mouseOver(screen.getByRole("option", { name: "Spell" }));
    await expect(screen.findByText("Selecting this option will give you:")).resolves.toBeInstanceOf(
      HTMLElement,
    );
    expect(screen.getByText("+20 Total DPS")).toBeInstanceOf(HTMLElement);
    expect(preview.mock.calls).toStrictEqual([["40", "Spell"]]);
  });

  it("does not preview the selected entry of a list", () => {
    vi.useFakeTimers();
    const preview = vi.fn<IpcClient["previewConfigValue"]>().mockResolvedValue([DELTA]);
    renderRow({ option: DAMAGE_TYPE, preview, shown: "Average" });
    hover("Enemy Damage Type:");
    fireEvent.click(screen.getByRole("combobox", { name: "Enemy Damage Type:" }));
    fireEvent.mouseOver(screen.getByRole("option", { name: "Average" }));
    vi.runAllTimers();
    expect(preview).not.toHaveBeenCalled();
  });

  it("locks the enemy damage type to the one of a boss skill preset", () => {
    renderRow({ bossPreset: PRESET, option: DAMAGE_TYPE, shown: "Physical" });
    const list = screen.getByRole<HTMLButtonElement>("combobox", { name: "Enemy Damage Type:" });
    expect(list.disabled).toBe(true);
    expect(list.textContent).toBe("Spell");
  });

  it("leaves the enemy damage type free without a preset", () => {
    renderRow({ option: DAMAGE_TYPE, shown: "Physical" });
    const list = screen.getByRole<HTMLButtonElement>("combobox", { name: "Enemy Damage Type:" });
    expect(list.disabled).toBe(false);
    expect(list.textContent).toBe("Physical");
  });

  it("forwards the preview over Tauri IPC and validates the deltas", async () => {
    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockResolvedValueOnce([DELTA])
      .mockResolvedValueOnce([DELTA])
      .mockResolvedValueOnce({});
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await expect(client.previewConfigValue("12", true)).resolves.toStrictEqual([DELTA]);
    await expect(client.previewConfigValue("40", "Spell")).resolves.toStrictEqual([DELTA]);
    await expect(client.previewConfigValue("12", false)).rejects.toThrow("preview_config_value");
    expect(invoke.mock.calls).toStrictEqual([
      ["preview_config_value", { id: "12", value: true }],
      ["preview_config_value", { id: "40", value: "Spell" }],
      ["preview_config_value", { id: "12", value: false }],
    ]);
  });
});
