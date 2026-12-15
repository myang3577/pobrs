// Helpers shared by the workbench tests.

// Null values mirror Rust.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, CalcsInspectView, CalcsSkillTarget, IpcClient } from "../backend/types";
import { createElement, useCallback, useState } from "react";
import { expect, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockInspectCalcs, withCellBreakdown } from "../backend/mock-build/skills";
import { App } from "../App";
import { CalcsTab } from "../tabs/CalcsTab";
import type { CalcsTabProps } from "../tabs/CalcsTab";
import type { JSX } from "react";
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
  Partial<Pick<CalcsTabProps, "inspectCalcs" | "onUpdateChoices" | "selectedStat">>;

async function noUpdate(): Promise<boolean> {
  await Promise.resolve();
  throw new Error("this test does not change choices");
}

/** The Calcs tab with the selected stat state that the app owns. */
function CalcsTabHarness(props: CalcsTabHarnessProps): JSX.Element {
  const [selectedStat, setSelectedStat] = useState<string | undefined>(props.selectedStat);
  const [prevProp, setPrevProp] = useState<string | undefined>(props.selectedStat);
  if (props.selectedStat !== prevProp) {
    setPrevProp(props.selectedStat);
    setSelectedStat(props.selectedStat);
  }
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

/** Waits until a picked item fills the custom item form with `slot`. */
async function waitForPickedSlot(slot: string): Promise<void> {
  await vi.waitFor(() => {
    expect(screen.getByLabelText<HTMLSelectElement>("Item slot").value).toBe(slot);
  });
}

function openTab(name: string): void {
  fireEvent.click(screen.getByRole("tab", { name }));
}

/** Opens the Configuration tab and waits for its options. */
async function openConfigTab(): Promise<void> {
  openTab("Configuration");
  await screen.findByRole("button", { name: "Show All Configurations" });
}

/** The label of the import box of the Import/Export tab. */
const IMPORT_BOX = "To import a build, enter URL or code here:";

/** Types into the import box of the Import/Export tab and waits for the check of the text. */
async function enterImportCode(input: string): Promise<void> {
  openTab("Import/Export Build");
  fireEvent.change(screen.getByLabelText(IMPORT_BOX), { target: { value: input } });
  await screen.findByText(/is valid|^Invalid input$/u);
}

/** Imports a valid build code, link, or XML with the import box of the Import/Export tab. */
async function submitImport(input: string): Promise<void> {
  await enterImportCode(input);
  fireEvent.click(screen.getByRole("button", { name: "Import" }));
}

/** Chooses the import mode of the import box: "active", "new", or "comparison". */
function chooseImportMode(mode: string): void {
  openTab("Import/Export Build");
  fireEvent.change(screen.getByLabelText("Import mode"), { target: { value: mode } });
}

/**
 * Imports a build and waits until it is the active build. An import to a build with a saved file
 * answers the warning of upstream. As upstream, a calculated build opens the Tree tab.
 */
async function importBuild(xml: string): Promise<void> {
  await submitImport(xml);
  await vi.waitFor(() => {
    const warning = screen.queryByRole("dialog", { name: "Build Import" });
    if (warning !== null) {
      fireEvent.click(within(warning).getByRole("button", { name: "Import" }));
    }
    const treeTab = screen.getByRole("tab", { name: "Tree" });
    const imported = screen.queryByText(/^Imported /u) !== null;
    expect(imported || treeTab.getAttribute("aria-selected") === "true").toBe(true);
  });
}

async function loadData(label: string): Promise<void> {
  openTab("Import/Export Build");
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

/** Selects the entry named `entry` in the drop-down list of the config option `label`. */
function chooseListEntry(label: string, entry: string): void {
  fireEvent.click(screen.getByRole("combobox", { name: label }));
  fireEvent.click(
    within(screen.getByRole("listbox", { name: label })).getByRole("option", { name: entry }),
  );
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
      // Upstream ends each label with a colon.
      (entry.querySelector("dt")?.textContent ?? "").replace(/:$/u, ""),
      entry.querySelector("dd")?.textContent ?? "",
    ]),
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

/** Opens Saved builds and presses `Ctrl+N` to start a new build. */
async function startNewBuild(): Promise<void> {
  fireEvent.click(screen.getByRole("button", { name: "Builds" }));
  await screen.findByRole("dialog", { name: "Saved builds" });
  fireEvent.keyDown(document, { ctrlKey: true, key: "n" });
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
  chooseListEntry,
  importBuild,
  loadData,
  nodePoint,
  openConfigTab,
  openTab,
  renderApp,
  renderLoadedPoe1,
  startNewBuild,
  statValues,
  submitImport,
  enterImportCode,
  waitForPickedSlot,
};

export { statChange, stubInspection } from "./fixtures/calc-inspection";
export { stubGemSlotSource, stubRanker } from "./fixtures/gem-ranker";
