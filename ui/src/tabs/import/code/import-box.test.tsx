// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  POE1_XML,
  createDeferred,
  currentBuild,
  enterImportCode,
  importBuild,
  openTab,
  renderApp,
  submitImport,
} from "../../../testing/test-support";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { IpcClient } from "../../../backend/types";
import { createIpcClient } from "../../../backend/ipc";

const LINK = "https://pobb.in/abc123";

function importButton(): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", {
    name: /^Import$|^Retrieving paste\.\.$/u,
  });
}

async function startPendingDownload(link = LINK): Promise<{
  readonly client: IpcClient;
  readonly pending: ReturnType<typeof createDeferred<string>>;
}> {
  const client = await renderApp();
  vi.spyOn(client, "importBuild");
  const pending = createDeferred<string>();
  vi.spyOn(client, "downloadBuildLink").mockReturnValueOnce(pending.promise);
  await submitImport(link);
  await vi.waitFor(() => {
    expect(importButton().textContent).toBe("Retrieving paste..");
  });
  return { client, pending };
}

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("import box of the Import/Export tab", () => {
  it("tells while the user types if the text is valid, as upstream", async () => {
    await renderApp();
    await enterImportCode(LINK);
    expect(screen.getByText("URL is valid (pobb.in)")).toBeInstanceOf(HTMLElement);
    expect(importButton().disabled).toBe(false);

    await enterImportCode(POE1_XML);
    expect(screen.getByText("XML is valid")).toBeInstanceOf(HTMLElement);
  });

  it("does not import text that is not a build code or a link of a build site", async () => {
    await renderApp();
    await enterImportCode("x");
    expect(screen.getByText("Invalid input")).toBeInstanceOf(HTMLElement);
    expect(importButton().disabled).toBe(true);

    await enterImportCode("https://example.com/abc");
    expect(importButton().disabled).toBe(true);
  });

  it("imports with Enter in the box", async () => {
    await renderApp();
    await enterImportCode(POE1_XML);
    fireEvent.keyDown(screen.getByLabelText("To import a build, enter URL or code here:"), {
      key: "Enter",
    });
    await expect(screen.findByText(/^Imported PoE 1/u)).resolves.toBeInstanceOf(HTMLElement);
  });
});

describe("import from a build site link", () => {
  it("downloads the build at once and shows that on the Import button", async () => {
    const client = await renderApp();
    const pending = createDeferred<string>();
    const download = vi.spyOn(client, "downloadBuildLink").mockReturnValue(pending.promise);

    await submitImport(LINK);
    await vi.waitFor(() => {
      expect(importButton().textContent).toBe("Retrieving paste..");
    });
    expect(importButton().disabled).toBe(true);
    expect(download).toHaveBeenCalledExactlyOnceWith(LINK);
    pending.resolve(POE1_XML);
    await screen.findByText(/^Imported PoE 1/u);
    expect(importButton().textContent).toBe("Import");
    const build = await currentBuild(client);
    expect(build.level).toBe(90);
  });

  it("shows the error of a failed download next to the box and keeps the build", async () => {
    const client = await renderApp();
    const before = await currentBuild(client);
    await submitImport("https://pobb.in/missing");
    await screen.findByText("pobb.in: the site does not have this build");
    expect(importButton().disabled).toBe(true);
    await expect(currentBuild(client)).resolves.toBe(before);
  });

  it("ignores a stale download error after the user enters a newer valid URL", async () => {
    const { pending } = await startPendingDownload("https://pobb.in/missing");

    await enterImportCode("https://pobb.in/valid");
    expect(importButton().textContent).toBe("Import");

    await act(async () => {
      pending.reject(new Error("pobb.in: the site does not have this build"));
      await Promise.resolve();
    });

    expect(screen.getByText("URL is valid (pobb.in)")).toBeInstanceOf(HTMLElement);
    expect(screen.queryByText("pobb.in: the site does not have this build")).toBeNull();
    expect(importButton().disabled).toBe(false);
  });

  it("does not import an abandoned download after editing the input", async () => {
    const { client, pending } = await startPendingDownload();
    fireEvent.change(screen.getByLabelText("To import a build, enter URL or code here:"), {
      target: { value: "" },
    });
    await act(async () => {
      pending.resolve(POE1_XML);
      await Promise.resolve();
    });
    expect(client.importBuild).not.toHaveBeenCalled();
  });

  it("does not import an abandoned download after switching tabs", async () => {
    const { client, pending } = await startPendingDownload();
    openTab("Notes");
    await act(async () => {
      pending.resolve(POE1_XML);
      await Promise.resolve();
    });
    expect(client.importBuild).not.toHaveBeenCalled();
  });

  it("guards unsaved changes after the download", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    openTab("Notes");
    fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Keep me" } });
    await screen.findByText("Unsaved changes");

    await submitImport(LINK);
    const guard = await screen.findByRole("dialog", { name: "Save changes" });
    fireEvent.click(within(guard).getByRole("button", { name: "Cancel" }));
    const build = await currentBuild(client);
    expect(build.notes).toBe("Keep me");
  });

  it("maps the link IPC commands", async () => {
    const found = { link: "https://pobb.in/abc", site: "pobb.in", url: "https://pobb.in/pob/abc" };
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

  it("maps the check IPC command of the import box", async () => {
    const link = { kind: "link", link: LINK, site: "pobb.in" };
    const invoke = vi.fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke.mockResolvedValueOnce(link).mockResolvedValueOnce({ kind: "code" });
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();
    await expect(client.checkBuildInput(LINK)).resolves.toStrictEqual(link);
    await expect(client.checkBuildInput("eNrt")).resolves.toStrictEqual({ kind: "code" });
    expect(invoke.mock.calls[0]).toStrictEqual(["check_build_input", { input: LINK }]);
    invoke.mockResolvedValueOnce({ kind: "other" });
    await expect(client.checkBuildInput("eNrt")).rejects.toThrow("unknown input kind");
  });
});
