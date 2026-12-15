// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import {
  POE1_XML,
  currentBuild,
  importBuild,
  openTab,
  renderApp,
} from "../../testing/test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { createIpcClient } from "../../backend/ipc";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

const NATIVE_RESPONSES: Readonly<Record<string, unknown>> = {
  export_build_file: null,
  import_build_file: {
    ascend_class_name: null,
    class_name: "Marauder",
    evaluated: false,
    game: "poe1",
    level: 1,
    stats: {},
    warnings: [],
  },
  "plugin:dialog|open": "/picked/dir",
  "plugin:dialog|save": null,
};

async function cancelPick(): Promise<undefined> {
  await Promise.resolve();
}

async function handleNativeInvoke(command: string): Promise<unknown> {
  return NATIVE_RESPONSES[command] ?? null;
}

describe("import tab native file pickers", () => {
  it("fills the data directory input on Browse without auto-loading and ignores cancel", async () => {
    const client = await renderApp();
    const loadSpy = vi.spyOn(client, "loadGameData");

    fireEvent.click(screen.getByRole("button", { name: "Browse PoE 1 data directory" }));
    const input = screen.getByLabelText<HTMLInputElement>("PoE 1 data directory");
    await vi.waitFor(() => {
      expect(input.value).toBe("/mock/poe1-data");
    });
    expect(loadSpy).not.toHaveBeenCalled();

    vi.spyOn(client, "pickPath").mockImplementationOnce(cancelPick);
    fireEvent.click(screen.getByRole("button", { name: "Browse PoE 1 data directory" }));
    await Promise.resolve();
    expect(input.value).toBe("/mock/poe1-data");
  });

  it("guards Open XML file when dirty and exports XML file without clearing dirty state", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    openTab("Notes");
    fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Dirty note" } });
    await screen.findByText("Unsaved changes");

    openTab("Import/Export Build");
    const exportSpy = vi.spyOn(client, "exportBuildFile");
    fireEvent.click(screen.getByRole("button", { name: "Save XML file…" }));
    await screen.findByText('Exported build XML to "/mock/export.xml".');
    expect(exportSpy).toHaveBeenCalledWith("/mock/export.xml");
    expect(screen.getByText("Unsaved changes")).toBeInstanceOf(HTMLElement);

    fireEvent.click(screen.getByRole("button", { name: "Open XML file…" }));
    const dialog = await screen.findByRole("dialog", { name: "Save changes" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    const afterCancel = await currentBuild(client);
    expect(afterCancel.notes).toBe("Dirty note");

    fireEvent.click(screen.getByRole("button", { name: "Open XML file…" }));
    const confirmDialog = await screen.findByRole("dialog", { name: "Save changes" });
    fireEvent.click(within(confirmDialog).getByRole("button", { name: "Don't Save" }));
    await vi.waitFor(() => {
      expect(screen.queryByText("Unsaved changes")).toBeNull();
    });
  });

  it("maps native picker and XML file IPC commands", async () => {
    const invoke = vi.fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke.mockImplementation(handleNativeInvoke);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await client.importBuildFile("/tmp/in.xml");
    await client.exportBuildFile("/tmp/out.xml");
    await expect(client.pickPath({ kind: "directory", title: "Pick dir" })).resolves.toBe(
      "/picked/dir",
    );
    await expect(client.pickPath({ kind: "save-xml", title: "Save XML" })).resolves.toBeUndefined();
    expect(invoke.mock.calls).toStrictEqual([
      ["import_build_file", { path: "/tmp/in.xml" }],
      ["export_build_file", { path: "/tmp/out.xml" }],
      ["plugin:dialog|open", { options: { directory: true, multiple: false, title: "Pick dir" } }],
      [
        "plugin:dialog|save",
        {
          options: {
            filters: [{ extensions: ["xml"], name: "Path of Building XML" }],
            title: "Save XML",
          },
        },
      ],
    ]);
  });

  it("shows an error instead of rejecting when a file dialog fails", async () => {
    const client = await renderApp();
    vi.spyOn(client, "pickPath").mockRejectedValue(new Error("dialog unavailable"));

    fireEvent.click(screen.getByRole("button", { name: "Browse PoE 1 data directory" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("The file dialog failed: dialog unavailable");

    fireEvent.click(screen.getByRole("button", { name: "Open XML file…" }));
    await vi.waitFor(() => {
      expect(screen.getByRole("alert").textContent).toBe(
        "The file dialog failed: dialog unavailable",
      );
    });
    expect(screen.getByLabelText<HTMLInputElement>("PoE 1 data directory").value).toBe("");
  });

  it("clears a file dialog error when a later import or data load runs", async () => {
    const client = await renderApp();
    vi.spyOn(client, "pickPath").mockRejectedValueOnce(new Error("dialog unavailable"));
    fireEvent.click(screen.getByRole("button", { name: "Browse PoE 1 data directory" }));
    await screen.findByText("The file dialog failed: dialog unavailable");

    await importBuild(POE1_XML);
    expect(screen.queryByText("The file dialog failed: dialog unavailable")).toBeNull();

    vi.spyOn(client, "pickPath").mockRejectedValueOnce(new Error("dialog unavailable"));
    fireEvent.click(screen.getByRole("button", { name: "Browse PoE 1 data directory" }));
    await screen.findByText("The file dialog failed: dialog unavailable");
    fireEvent.change(screen.getByLabelText("PoE 1 data directory"), {
      target: { value: "/data" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Load PoE 1 data" }));
    await screen.findByText("Loaded PoE 1 game data.");
    expect(screen.queryByText("The file dialog failed: dialog unavailable")).toBeNull();
  });

  it("clears a file dialog error when a top-bar action switches the game or build", async () => {
    const client = await renderApp();
    const failure = "The file dialog failed: dialog unavailable";
    async function failPick(): Promise<void> {
      vi.spyOn(client, "pickPath").mockRejectedValueOnce(new Error("dialog unavailable"));
      fireEvent.click(screen.getByRole("button", { name: "Browse PoE 1 data directory" }));
      await screen.findByText(failure);
    }

    await failPick();
    fireEvent.click(screen.getByRole("button", { name: "PoE 2" }));
    await screen.findByRole("button", { name: "PoE 2", pressed: true });
    expect(screen.queryByText(failure)).toBeNull();

    await failPick();
    fireEvent.click(screen.getByRole("button", { name: "Builds" }));
    await screen.findByRole("dialog", { name: "Saved builds" });
    fireEvent.keyDown(document, { ctrlKey: true, key: "n" });
    await screen.findByText("Started a new PoE 2 build.");
    expect(screen.queryByText(failure)).toBeNull();
  });
});
