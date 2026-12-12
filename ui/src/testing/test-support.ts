// Helpers shared by the workbench tests.

// Null values mirror Rust.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildView,
  CalcsInspectView,
  CalcsSkillTarget,
  Game,
  IpcClient,
  StatDelta,
} from "../backend/types";
import { createElement, useCallback, useState } from "react";
import { expect, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import {
  mockCalcSections,
  mockInspectCalcs,
  withCellBreakdown,
} from "../backend/mock-build/skills";
import { App } from "../App";
import { CalcsTab } from "../tabs/CalcsTab";
import type { CalcsTabProps } from "../tabs/CalcsTab";
import type { GemRanker } from "../tabs/skills/ranking/format-rank";
import type { JSX } from "react";
import { NEW_TAB_VISIBILITY } from "../tabs/skills/ranking/format-rank";
import { createMockClient } from "../backend/mock-backend";
import { fitTransform } from "../tree/tree-geometry";

const POE1_XML = '<PathOfBuilding><Build level="90"/></PathOfBuilding>';
const POE2_XML = '<PathOfBuilding2><Build level="90"/></PathOfBuilding2>';

/** A promise that the test settles by hand. */
interface Deferred<TValue> {
  readonly promise: Promise<TValue>;
  readonly reject: (reason: Error) => void;
  readonly resolve: (value: TValue) => void;
}

function createDeferred<TValue>(): Deferred<TValue> {
  const holder: { fail?: (reason: Error) => void; finish?: (value: TValue) => void } = {};
  // oxlint-disable-next-line promise/avoid-new
  const promise = new Promise<TValue>((resolve, reject) => {
    holder.finish = resolve;
    holder.fail = reject;
  });
  function finish(value: TValue): void {
    holder.finish?.(value);
  }
  function fail(reason: Error): void {
    holder.fail?.(reason);
  }
  return { promise, reject: fail, resolve: finish };
}

type CalcsTabHarnessProps = Omit<
  CalcsTabProps,
  "inspectCalcs" | "onSelectedStatChange" | "onUpdateChoices" | "selectedStat"
> &
  Partial<Pick<CalcsTabProps, "inspectCalcs" | "onUpdateChoices">>;

async function noUpdate(): Promise<boolean> {
  await Promise.resolve();
  throw new Error("this test does not change choices");
}

/** The Calcs tab with the selected stat state that the app owns. */
function CalcsTabHarness(props: CalcsTabHarnessProps): JSX.Element {
  const [selectedStat, setSelectedStat] = useState<string>();
  const { build } = props;
  const inspectMain = useCallback(
    async (target: CalcsSkillTarget, cell?: string): Promise<CalcsInspectView> => {
      await Promise.resolve();
      const view = mockInspectCalcs(build, new Set(["poe1", "poe2"]), target);
      return withCellBreakdown(build, view, cell);
    },
    [build],
  );
  return createElement(CalcsTab, {
    inspectCalcs: inspectMain,
    onUpdateChoices: noUpdate,
    ...props,
    onSelectedStatChange: setSelectedStat,
    selectedStat,
  });
}

async function renderApp(): Promise<IpcClient> {
  const client = createMockClient();
  render(createElement(App, { client }));
  await screen.findByText("Game data: Not Loaded");
  return client;
}

function openTab(name: string): void {
  fireEvent.click(screen.getByRole("tab", { name }));
}

/** Opens the Config tab and waits for its options. */
async function openConfigTab(): Promise<void> {
  openTab("Config");
  await screen.findByLabelText("Search config options");
}

function submitImport(input: string): void {
  openTab("Import/Export");
  fireEvent.change(screen.getByLabelText("Build share code, link, or XML"), {
    target: { value: input },
  });
  fireEvent.click(screen.getByRole("button", { name: "Import" }));
}

/** Chooses the import mode of the import box: "active", "new", or "comparison". */
function chooseImportMode(mode: string): void {
  openTab("Import/Export");
  fireEvent.change(screen.getByLabelText("Import mode"), { target: { value: mode } });
}

async function importBuild(xml: string): Promise<void> {
  submitImport(xml);
  await screen.findByRole("status");
}

async function loadData(label: string): Promise<void> {
  openTab("Import/Export");
  fireEvent.change(screen.getByLabelText(`${label} data directory`), {
    target: { value: "/data" },
  });
  fireEvent.click(screen.getByRole("button", { name: `Load ${label} data` }));
  await screen.findByText(`Loaded ${label} game data.`);
}

/** A mock client with an App that has PoE 1 data and a build loaded. */
async function renderLoadedPoe1(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  return client;
}

/** The active build of the client. */
async function currentBuild(client: IpcClient): Promise<BuildView> {
  const build = await client.getBuildView();
  if (build === undefined) {
    throw new Error("no build is imported");
  }
  return build;
}

function selectedValue(label: string): string {
  return screen.getByLabelText<HTMLSelectElement>(label).value;
}

/** The character that the top bar shows. */
interface HeaderCharacter {
  readonly className: string;
  /** Empty or absent for no ascendancy. */
  readonly ascendancy?: string;
  readonly level: number;
}

/**
 * Waits until the top bar shows the class, ascendancy, and level of `expected`. The level field
 * shows its draft until the edit is saved, so after a level edit wait for the saved build first.
 */
async function findHeader(expected: HeaderCharacter): Promise<void> {
  await vi.waitFor(() => {
    expect({
      ascendancy: selectedValue("Ascendancy"),
      className: selectedValue("Character class"),
      level: screen.getByLabelText<HTMLInputElement>("Character level").value,
    }).toStrictEqual({
      ascendancy: expected.ascendancy ?? "",
      className: expected.className,
      level: String(expected.level),
    });
  });
}

/** The notes of the active build. */
async function currentNotes(client: IpcClient): Promise<string> {
  const build = await currentBuild(client);
  return build.notes;
}

/** Label and value text of each stat row in the container. */
function statValues(scope: HTMLElement): Record<string, string> {
  const rows = [...scope.querySelectorAll(".stat-row")];
  return Object.fromEntries(
    rows.map((entry) => [
      entry.querySelector("dt")?.textContent ?? "",
      entry.querySelector("dd")?.textContent ?? "",
    ]),
  );
}

/** Names in the All Calculated Stats table of the Calcs tab. */
function inspectorStatNames(): string[] {
  const region = screen.getByRole("region", { name: "All Calculated Stats" });
  return [...region.querySelectorAll("tbody tr td:first-child")].map(
    (cell) => cell.textContent ?? "",
  );
}

/** An evaluated build of the game of the XML, from a mock client that has data for both games. */
async function evaluatedBuild(xml: string): Promise<BuildView> {
  const client = createMockClient();
  await client.loadGameData("poe1", "/data");
  await client.loadGameData("poe2", "/data");
  await client.importBuild(xml, "new");
  return currentBuild(client);
}

/**
 * The canvas position of the first PoE 1 demo node with this kind. Without layout the canvas
 * has the default 800x600 size.
 */
async function nodePoint(kind: string): Promise<{ clientX: number; clientY: number }> {
  const mock = createMockClient();
  await mock.loadGameData("poe1", "/data");
  const graph = await mock.getTreeViewportData("poe1");
  const nodes = graph?.nodes ?? [];
  const view = fitTransform(nodes, { height: 600, width: 800 });
  const target = nodes.find((node) => node.kind === kind);
  if (target === undefined) {
    throw new Error(`missing node of kind ${kind}`);
  }
  return {
    clientX: target.x * view.scale + view.offsetX,
    clientY: target.y * view.scale + view.offsetY,
  };
}

/**
 * A gem ranker for components that a test renders without ranking. Its mock client has no
 * build, so each request fails.
 */
function stubRanker(game: Game): GemRanker {
  return {
    buildRevision: 0,
    game,
    rank: createMockClient().rankGems,
    visibility: NEW_TAB_VISIBILITY,
  };
}

/** A stubbed Calcs inspection response with an overridden `TotalDPS`. */
const NONE = 0;

/** A change of a stat as the backend gives it. */
function statChange(stat: string, before: number, after: number): StatDelta {
  const delta = after - before;
  let sign = "";
  if (delta > NONE) {
    sign = "+";
  }
  return { after, before, delta, improved: delta > NONE, line: `${sign}${delta} ${stat}`, stat };
}

function stubInspection(build: BuildView, totalDps: number): CalcsInspectView {
  return {
    cell_breakdown: undefined,
    flags: build.flags,
    full_dps_skills: build.full_dps_skills,
    has_minion: false,
    non_finite_stats: build.non_finite_stats,
    sections: mockCalcSections(build, { ...build.stats, TotalDPS: totalDps }),
    skill_choices: build.skill_choices,
    stats: { ...build.stats, TotalDPS: totalDps },
    strings: build.strings,
    warnings: build.warnings,
  };
}

export {
  CalcsTabHarness,
  POE1_XML,
  POE2_XML,
  createDeferred,
  currentBuild,
  currentNotes,
  evaluatedBuild,
  findHeader,
  chooseImportMode,
  importBuild,
  inspectorStatNames,
  loadData,
  nodePoint,
  openConfigTab,
  openTab,
  renderApp,
  renderLoadedPoe1,
  statValues,
  statChange,
  stubInspection,
  stubRanker,
  submitImport,
};
