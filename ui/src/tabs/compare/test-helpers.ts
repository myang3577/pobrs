// Puts a compared build in the Compare tab, for the tests of its views.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, IpcClient } from "../../backend/types";
import { chooseImportMode, openTab, submitImport } from "../../testing/test-support";
import { fireEvent, screen, within } from "@testing-library/react";

/** Exports the active build with one edit, and undoes the edit. */
async function changedExport(
  client: IpcClient,
  change: (client: IpcClient) => Promise<BuildView>,
): Promise<string> {
  await change(client);
  const { xml } = await client.exportBuild();
  await client.undoBuild();
  return xml;
}

/** Imports `xml` through "Import..." of the Compare tab with the name `Rival`. */
async function importRival(xml: string): Promise<void> {
  openTab("Compare");
  fireEvent.click(screen.getByRole("button", { name: "Import..." }));
  const dialog = await screen.findByRole("dialog", { name: "Import Comparison Build" });
  fireEvent.change(within(dialog).getByLabelText("Build code or URL"), { target: { value: xml } });
  fireEvent.change(within(dialog).getByLabelText("Name"), { target: { value: "Rival" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Import" }));
  await screen.findByRole("group", { name: "Compared build sets" });
}

/** Compares the active build with a copy that has the one edit `change`. */
async function compareWithChanged(
  client: IpcClient,
  change: (client: IpcClient) => Promise<BuildView>,
): Promise<void> {
  await importRival(await changedExport(client, change));
}

/** Imports a build as comparison from the Import tab and opens the view `name`. */
async function openComparedView(name: string): Promise<void> {
  chooseImportMode("comparison");
  await submitImport('<PathOfBuilding><Build level="42"/></PathOfBuilding>');
  await screen.findByRole("group", { name: "Compared build sets" });
  const views = screen.getByRole("tablist", { name: "Compare views" });
  fireEvent.click(within(views).getByRole("tab", { name }));
}

export { compareWithChanged, openComparedView };
