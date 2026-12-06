// Helpers shared by the workbench tests.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, CalcsInspectView, Game, IpcClient } from "../backend/types";
import { createElement, useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { App } from "../App";
import { CalcsTab } from "../tabs/CalcsTab";
import type { CalcsTabProps } from "../tabs/CalcsTab";
import type { JSX } from "react";
import type { SupportRanker } from "../tabs/skills/ranking/format-rank";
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
  "inspectCalcs" | "onSelectedStatChange" | "selectedStat"
> & { readonly inspectCalcs?: CalcsTabProps["inspectCalcs"] };

async function noInspection(): Promise<CalcsInspectView> {
  await Promise.resolve();
  throw new Error("this test does not calculate other skills");
}

/** The Calcs tab with the selected stat state that the app owns. */
function CalcsTabHarness(props: CalcsTabHarnessProps): JSX.Element {
  const [selectedStat, setSelectedStat] = useState<string>();
  return createElement(CalcsTab, {
    inspectCalcs: noInspection,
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

function submitImport(input: string): void {
  openTab("Import");
  fireEvent.change(screen.getByLabelText("Build share code or XML"), { target: { value: input } });
  fireEvent.click(screen.getByRole("button", { name: "Import" }));
}

async function importBuild(xml: string): Promise<void> {
  submitImport(xml);
  await screen.findByRole("status");
}

async function loadData(label: string): Promise<void> {
  openTab("Import");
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

/** Cap state of a resistance row (`capped` or `uncapped`). */
function capState(scope: HTMLElement, label: string): string | undefined {
  const rows = [...scope.querySelectorAll<HTMLElement>(".stat-row")];
  const found = rows.find((entry) => entry.querySelector("dt")?.textContent === label);
  return found?.querySelector<HTMLElement>("dd")?.dataset["cap"];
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
  await client.importBuild(xml);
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
 * A support ranker for components that a test renders without ranking. Its mock client has no
 * build, so each request fails.
 */
function stubRanker(game: Game): SupportRanker {
  return { buildRevision: 0, game, rank: createMockClient().rankSupportGems };
}

/** A stubbed Calcs inspection response with an overridden `TotalDPS`. */
function stubInspection(build: BuildView, totalDps: number): CalcsInspectView {
  return {
    flags: build.flags,
    full_dps_skills: build.full_dps_skills,
    non_finite_stats: build.non_finite_stats,
    stats: { ...build.stats, TotalDPS: totalDps },
    strings: build.strings,
    warnings: build.warnings,
  };
}

export {
  CalcsTabHarness,
  POE1_XML,
  POE2_XML,
  capState,
  createDeferred,
  currentBuild,
  currentNotes,
  evaluatedBuild,
  importBuild,
  inspectorStatNames,
  loadData,
  nodePoint,
  openTab,
  renderApp,
  renderLoadedPoe1,
  statValues,
  stubInspection,
  stubRanker,
  submitImport,
};
