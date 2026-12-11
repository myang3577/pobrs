// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  POE1_XML,
  createDeferred,
  currentBuild,
  importBuild,
  openTab,
  renderApp,
  submitImport,
} from "../../testing/test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { createIpcClient } from "../../backend/ipc";

const LINK = "https://pobb.in/abc123";

async function openLinkDialog(link = LINK): Promise<HTMLElement> {
  submitImport(link);
  return screen.findByRole("dialog", { name: "Import from pobb.in" });
}

function click(dialog: HTMLElement, name: string): void {
  fireEvent.click(within(dialog).getByRole("button", { name }));
}

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("import from a build site link", () => {
  it("downloads only after the user confirms the address", async () => {
    const client = await renderApp();
    const download = vi.spyOn(client, "downloadBuildLink");

    const dialog = await openLinkDialog();
    expect(within(dialog).getByText("https://pobb.in/pob/abc123")).toBeInstanceOf(HTMLElement);
    click(dialog, "Cancel");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(download).not.toHaveBeenCalled();

    click(await openLinkDialog(), "Download");
    await screen.findByText(/^Imported PoE 1/u);
    expect(download).toHaveBeenCalledExactlyOnceWith(LINK);
    const build = await currentBuild(client);
    expect(build.level).toBe(90);
  });

  it("does not ask for text that is not a link", async () => {
    const client = await renderApp();
    const find = vi.spyOn(client, "findBuildLink");
    await importBuild(POE1_XML);
    expect(find).not.toHaveBeenCalled();
  });

  it("shows an error for a link of another site and downloads nothing", async () => {
    const client = await renderApp();
    const download = vi.spyOn(client, "downloadBuildLink");
    submitImport("https://example.com/abc");
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("not a link to a build on a supported site");
    expect(download).not.toHaveBeenCalled();
  });

  it("shows the error of a failed download and keeps the build", async () => {
    const client = await renderApp();
    const before = await currentBuild(client);
    const dialog = await openLinkDialog("https://pobb.in/missing");
    click(dialog, "Download");
    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toBe("pobb.in: the site does not have this build");
    await expect(currentBuild(client)).resolves.toBe(before);
  });

  it("does not import a download that ends after Cancel", async () => {
    const client = await renderApp();
    const pending = createDeferred<string>();
    vi.spyOn(client, "downloadBuildLink").mockReturnValue(pending.promise);
    const importSpy = vi.spyOn(client, "importBuild");
    const dialog = await openLinkDialog();
    click(dialog, "Download");
    await within(dialog).findByRole("button", { name: "Downloading…" });
    click(dialog, "Cancel");
    pending.resolve(POE1_XML);
    await pending.promise;
    await Promise.resolve();
    expect(importSpy).not.toHaveBeenCalled();
  });

  it("guards unsaved changes after the download", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    openTab("Notes");
    fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Keep me" } });
    fireEvent.click(screen.getByRole("button", { name: "Save notes" }));
    await screen.findByText("Unsaved changes");

    const dialog = await openLinkDialog();
    click(dialog, "Download");
    const guard = await screen.findByRole("dialog", { name: "Discard unsaved changes?" });
    click(guard, "Cancel");
    const build = await currentBuild(client);
    expect(build.notes).toBe("Keep me");
  });

  it("maps the link IPC commands", async () => {
    const found = { site: "pobb.in", url: "https://pobb.in/pob/abc" };
    const invoke = vi.fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke.mockResolvedValueOnce(found).mockResolvedValueOnce("eNrt");
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();
    await expect(client.findBuildLink(LINK)).resolves.toStrictEqual(found);
    await expect(client.downloadBuildLink(LINK)).resolves.toBe("eNrt");
    expect(invoke.mock.calls).toStrictEqual([
      ["find_build_link", { input: LINK }],
      ["download_build_link", { input: LINK }],
    ]);
    invoke.mockResolvedValueOnce(null);
    await expect(client.findBuildLink("eNrt")).resolves.toBeUndefined();
    invoke.mockResolvedValueOnce(7);
    await expect(client.downloadBuildLink(LINK)).rejects.toThrow("expected a string");
  });
});
