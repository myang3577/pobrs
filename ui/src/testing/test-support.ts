// Helpers shared by the workbench tests.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, IpcClient } from "../backend/types";
import { fireEvent, render, screen } from "@testing-library/react";
import { App } from "../App";
import { createElement } from "react";
import { createMockClient } from "../backend/mock-backend";
import { fitTransform } from "../tree/tree-geometry";

const POE1_XML = '<PathOfBuilding><Build level="90"/></PathOfBuilding>';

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

/** The active build of the client. */
async function currentBuild(client: IpcClient): Promise<BuildView> {
  const build = await client.getBuildView();
  if (build === undefined) {
    throw new Error("no build is imported");
  }
  return build;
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

export {
  POE1_XML,
  currentBuild,
  importBuild,
  loadData,
  nodePoint,
  openTab,
  renderApp,
  submitImport,
};
