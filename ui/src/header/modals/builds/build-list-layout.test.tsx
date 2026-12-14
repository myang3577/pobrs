// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Stubs of async interfaces return their values without an await.
/* oxlint-disable typescript/require-await */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, SavedBuildList } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { BuildXmlFiles } from "./forms/XmlFileButtons";
import { BuildsModal } from "./BuildsModal";
import type { SavedBuilds } from "../../../state/saved-builds/use-saved-builds";
import { clickToolbar } from "./test-helpers";

const LIST: SavedBuildList = {
  builds: [
    {
      ascend_class_name: "Juggernaut",
      class_name: "Marauder",
      game: "poe1",
      level: 90,
      modified: 1,
      path: "Jugg",
    },
  ],
  folders: [{ modified: 2, path: "Acts" }],
};

async function fail(): Promise<never> {
  await Promise.resolve();
  throw new Error("not used");
}

/** A file dialog that the user cancels. */
async function cancelPick(): Promise<undefined> {
  await Promise.resolve();
}

function savedBuilds(): SavedBuilds {
  return {
    compare: fail,
    copy: fail,
    createFolder: fail,
    evaluate: fail,
    list: async () => LIST,
    load: fail,
    loadWithBanner: fail,
    remove: fail,
    rename: fail,
    save: fail,
    saveWithBanner: fail,
    version: 0,
  };
}

interface Options {
  readonly game?: Game;
  readonly hasUnsavedChanges?: () => boolean;
  readonly onNewBuild?: () => void;
  readonly xmlFiles?: BuildXmlFiles;
  readonly onClose?: () => void;
}

function noUnsavedChanges(): boolean {
  return false;
}

/** Renders the dialog and waits for its list. */
async function renderDialog(options: Options = {}): Promise<HTMLElement> {
  const {
    game = "poe1",
    hasUnsavedChanges = noUnsavedChanges,
    onNewBuild,
    xmlFiles: files,
    onClose = vi.fn<() => void>(),
  } = options;
  render(
    <BuildsModal
      game={game}
      savedBuilds={savedBuilds()}
      canSave
      activeBuildName={null}
      hasUnsavedChanges={hasUnsavedChanges}
      onGuardedLoad={vi.fn<(name: string) => void>()}
      onNewBuild={onNewBuild}
      xmlFiles={files}
      onClose={onClose}
    />,
  );
  const dialog = screen.getByRole("dialog", { name: "Saved builds" });
  await within(dialog).findByRole("option", { name: "Jugg" });
  return dialog;
}

/** A button by its text, with ` (disabled)` when it is, and another control by its label. */
function controlText(control: Element): string {
  if (!(control instanceof HTMLButtonElement)) {
    return control.getAttribute("aria-label") ?? "";
  }
  if (control.disabled) {
    return `${control.textContent} (disabled)`;
  }
  return control.textContent;
}

function toolbarControls(dialog: HTMLElement): readonly string[] {
  const [toolbar] = dialog.querySelectorAll(".builds-toolbar");
  return [...(toolbar?.querySelectorAll("button, select") ?? [])].map((control) =>
    controlText(control),
  );
}

function xmlFiles(): BuildXmlFiles {
  return {
    onGuardedOpen: vi.fn<(path: string) => void>(),
    onOpen: vi.fn<(path: string) => Promise<string>>(async (path) => `Imported "${path}".`),
    onPickPath: vi.fn<BuildXmlFiles["onPickPath"]>(async ({ kind }) => `/picked/${kind}.xml`),
    onSave: vi.fn<(path: string) => Promise<string>>(
      async (path) => `Exported build XML to "${path}".`,
    ),
  };
}

describe("saved build list of upstream BuildList.lua", () => {
  it("has the toolbar, the search, the path, and the two columns of upstream", async () => {
    const dialog = await renderDialog({ onNewBuild: vi.fn<() => void>() });
    expect(toolbarControls(dialog)).toStrictEqual([
      "New",
      "New Folder",
      "Open (disabled)",
      "Copy (disabled)",
      "Rename (disabled)",
      "Delete (disabled)",
      "Sort builds",
    ]);
    expect(within(dialog).getByLabelText<HTMLInputElement>("Search").placeholder).toBe(
      "(e.g. class:assassin myfilename)",
    );
    const path = within(dialog).getByRole("navigation", { name: "Folder path" });
    expect(within(path).getByRole("button").textContent).toBe("Builds");
    const rows = within(dialog)
      .getAllByRole("option", { name: /Jugg|Acts/u })
      .map((row) => [...row.children].map((cell) => cell.textContent));
    expect(rows).toStrictEqual([
      [">> Acts", ""],
      ["Jugg", "Level 90 Juggernaut"],
    ]);

    fireEvent.click(within(dialog).getByRole("option", { name: "Jugg" }));
    expect(toolbarControls(dialog)).toContain("Open");
  });

  it("names a PoE 2 class in the search example", async () => {
    const dialog = await renderDialog({ game: "poe2" });
    expect(within(dialog).getByLabelText<HTMLInputElement>("Search").placeholder).toBe(
      "(e.g. class:invoker myfilename)",
    );
    expect(toolbarControls(dialog)[0]).toBe("New (disabled)");
  });

  it("starts a new build with New and closes the dialog", async () => {
    const onNewBuild = vi.fn<() => void>();
    const onClose = vi.fn<() => void>();
    const dialog = await renderDialog({ onClose, onNewBuild });
    await clickToolbar(dialog, "New");
    expect([onClose.mock.calls.length, onNewBuild.mock.calls.length]).toStrictEqual([1, 1]);
  });
});

function xmlButton(
  dialog: HTMLElement,
  name: "Open XML file…" | "Save XML file…",
): HTMLButtonElement {
  return within(dialog).getByRole<HTMLButtonElement>("button", { name });
}

describe("build XML files", () => {
  it("keeps the dialog open and shows the result banner after Open and Save XML file", async () => {
    const files = xmlFiles();
    const onClose = vi.fn<() => void>();
    const dialog = await renderDialog({ onClose, xmlFiles: files });
    fireEvent.click(xmlButton(dialog, "Open XML file…"));
    const openNotice = await within(dialog).findByRole("status");
    expect(openNotice.textContent).toBe('Imported "/picked/open-xml.xml".');
    expect(files.onOpen).toHaveBeenCalledWith("/picked/open-xml.xml");

    fireEvent.click(xmlButton(dialog, "Save XML file…"));
    await vi.waitFor(() => {
      expect(within(dialog).getByRole("status").textContent).toBe(
        'Exported build XML to "/picked/save-xml.xml".',
      );
    });
    expect(files.onSave).toHaveBeenCalledWith("/picked/save-xml.xml");
    expect(onClose).not.toHaveBeenCalled();
  });

  it("shows Open and Save XML file errors in the dialog banner without closing", async () => {
    const files = xmlFiles();
    vi.mocked(files.onOpen).mockRejectedValueOnce(new Error("invalid build XML"));
    vi.mocked(files.onSave).mockRejectedValueOnce(new Error("permission denied"));
    const onClose = vi.fn<() => void>();
    const dialog = await renderDialog({ onClose, xmlFiles: files });

    fireEvent.click(xmlButton(dialog, "Open XML file…"));
    const openError = await within(dialog).findByRole("alert");
    expect(openError.textContent).toBe("invalid build XML");
    expect(within(dialog).queryByRole("status")).toBeNull();

    fireEvent.click(xmlButton(dialog, "Save XML file…"));
    await vi.waitFor(() => {
      expect(within(dialog).getByRole("alert").textContent).toBe("permission denied");
    });
    expect(onClose).not.toHaveBeenCalled();
  });

  it("closes and delegates Open XML file to the unsaved-changes guard when dirty", async () => {
    const files = xmlFiles();
    const onClose = vi.fn<() => void>();
    const dialog = await renderDialog({
      hasUnsavedChanges: () => true,
      onClose,
      xmlFiles: files,
    });
    fireEvent.click(xmlButton(dialog, "Open XML file…"));
    await vi.waitFor(() => {
      expect(files.onGuardedOpen).toHaveBeenCalledWith("/picked/open-xml.xml");
    });
    expect([onClose.mock.calls.length, vi.mocked(files.onOpen).mock.calls.length]).toStrictEqual([
      1, 0,
    ]);
  });

  it("does nothing when the user cancels, and shows a failed file dialog", async () => {
    const files = xmlFiles();
    vi.mocked(files.onPickPath)
      .mockImplementationOnce(cancelPick)
      .mockRejectedValueOnce(new Error("dialog unavailable"));
    const onClose = vi.fn<() => void>();
    const dialog = await renderDialog({ onClose, xmlFiles: files });
    fireEvent.click(xmlButton(dialog, "Open XML file…"));
    const save = xmlButton(dialog, "Save XML file…");
    await vi.waitFor(() => {
      expect([vi.mocked(files.onPickPath).mock.calls.length, save.disabled]).toStrictEqual([
        1,
        false,
      ]);
    });
    fireEvent.click(save);
    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toBe("The file dialog failed: dialog unavailable");
    expect(
      [files.onOpen, files.onGuardedOpen, files.onSave, onClose].map(
        (spy) => vi.mocked(spy).mock.calls,
      ),
    ).toStrictEqual([[], [], [], []]);
  });

  it("has no XML file buttons where the dialog saves before another action", async () => {
    const dialog = await renderDialog();
    expect(within(dialog).queryByRole("button", { name: "Open XML file…" })).toBeNull();
  });
});
