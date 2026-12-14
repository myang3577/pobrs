// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { ConfigTab } from "../tabs/config/ConfigTab";
import { ImportTab } from "../tabs/import/ImportTab";
import type { JSX } from "react";
import { NotesTab } from "../tabs/notes/NotesTab";
import { PartyTab } from "../tabs/party/PartyTab";
import type { WorkspaceProps } from "./props";
import { isGameLoaded } from "./props";

/** The panels of the tabs that edit the inputs of a build: config, import, notes, and party. */
const PANELS: Readonly<
  Record<"Config" | "Import" | "Notes" | "Party", (props: WorkspaceProps) => JSX.Element>
> = {
  Config: ({ build, workbench }) => (
    <ConfigTab
      key={workbench.buildGeneration}
      build={build}
      game={workbench.status?.active_game ?? "poe1"}
      loaded={isGameLoaded(workbench)}
      edits={workbench.edits}
      buildGeneration={workbench.buildGeneration}
      drafts={workbench.drafts}
      listConfigOptions={workbench.listConfigOptions}
      previewConfigValue={workbench.previewConfigValue}
      previewCustomModBlock={workbench.previewCustomModBlock}
      checkCustomModLines={workbench.checkCustomModLines}
      listModBrowserEntries={workbench.listModBrowserEntries}
    />
  ),
  Import: ({
    build,
    workbench,
    onImport,
    onCompareImport,
    onImportFile,
    focusImport,
    onImportFocused,
  }) => (
    <ImportTab
      status={workbench.status}
      build={build}
      buildGeneration={workbench.buildGeneration}
      error={workbench.error}
      notice={workbench.notice}
      exported={workbench.edits.exported}
      files={{
        onExportFile: workbench.handleExportFile,
        onImportFile,
        onPickPath: workbench.pickPath,
      }}
      links={workbench}
      buildPlanner={workbench}
      plannerDraft={workbench.drafts.buildPlanner}
      onSetPlannerGeneratedItemText={workbench.edits.handleSetBuildPlannerGeneratedItemText}
      onExport={workbench.edits.handleExport}
      onEditParty={workbench.edits.handleEditParty}
      onImport={onImport}
      onCompare={onCompareImport}
      onLoadData={workbench.handleLoadData}
      focusImport={focusImport}
      onImportFocused={onImportFocused}
    />
  ),
  Notes: ({ build, workbench }) => (
    <NotesTab
      key={workbench.buildGeneration}
      notes={build?.notes}
      onSave={workbench.edits.handleSaveNotes}
      buildGeneration={workbench.buildGeneration}
      drafts={workbench.drafts}
    />
  ),
  Party: ({ build, workbench }) => (
    <PartyTab
      key={workbench.buildGeneration}
      party={build?.party}
      links={workbench}
      onEdit={workbench.edits.handleEditParty}
    />
  ),
};

export { PANELS };
