import type { BuildView, IpcClient, SetBuildHeaderInput } from "../../../backend/types";
import { POE1_XML, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { App } from "../../../App";
import { StrictMode } from "react";
import { createMockClient } from "../../../backend/mock-backend";

const STARTUP_ERROR = "The last build did not open.";
const VIEW_ERROR = "The build view failed.";
const EXPORT_COUNT_ON_OPEN = 1;
const EXPORT_COUNT_AFTER_EDIT = 2;

afterEach(() => {
  Reflect.deleteProperty(navigator, "clipboard");
});

function shareCodeField(): HTMLTextAreaElement {
  return screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Share code" });
}

function stubClipboardWrite(): ReturnType<typeof vi.fn<(text: string) => Promise<void>>> {
  const spy = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
  Reflect.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: spy } });
  return spy;
}

async function renderWithStartupError(): Promise<IpcClient> {
  const client = createMockClient();
  await client.importBuild(POE1_XML, "new");
  const status = await client.getAppStatus();
  vi.spyOn(client, "getAppStatus").mockResolvedValue({
    ...status,
    last_build_error: STARTUP_ERROR,
  });
  render(
    <StrictMode>
      <App client={client} />
    </StrictMode>,
  );
  await screen.findByText(STARTUP_ERROR);
  return client;
}

function editLevel(level: string): void {
  const input = screen.getByRole("spinbutton", { name: "Character level" });
  fireEvent.change(input, { target: { value: level } });
  fireEvent.blur(input);
}

function xmlOf(code: string): string {
  return atob(code.replaceAll("-", "+").replaceAll("_", "/"));
}

async function openPreviewWithShareCode(): Promise<string> {
  openTab("Preview");
  await screen.findByRole("button", { name: "Copy share code" });
  return shareCodeField().value;
}

async function editAndCopyShareCode(level: string): Promise<void> {
  editLevel(level);
  await vi.waitFor(() => {
    expect(xmlOf(shareCodeField().value)).toContain(`level="${level}"`);
  });
  fireEvent.click(screen.getByRole("button", { name: "Copy share code" }));
  await screen.findByText("Copied!");
}

/** Renders a build whose next header edit commits in the backend, then fails to return the view. */
async function renderWithFailingHeaderView(): Promise<IpcClient> {
  const client = await renderLoadedPoe1();
  const commit = client.setBuildHeader.bind(client);
  vi.spyOn(client, "setBuildHeader").mockImplementationOnce(
    async (input: SetBuildHeaderInput): Promise<BuildView> => {
      await commit(input);
      throw new Error(VIEW_ERROR);
    },
  );
  return client;
}

async function openExportModalShareCode(): Promise<string> {
  fireEvent.click(screen.getByRole("button", { name: "Export" }));
  const dialog = within(await screen.findByRole("dialog", { name: "Export build" }));
  return dialog.getByLabelText<HTMLTextAreaElement>("Share code").value;
}

describe("preview share code", () => {
  it("loads the read-only code once and preserves the workbench notice", async () => {
    const client = await renderLoadedPoe1();
    const notice = screen.getByRole("status").textContent;
    const expected = await client.exportBuild();
    const exportBuild = vi.spyOn(client, "exportBuild");

    await expect(openPreviewWithShareCode()).resolves.toBe(expected.share_code);
    expect(shareCodeField().readOnly).toBe(true);
    openTab("Import/Export");
    expect(screen.getByRole("status").textContent).toBe(notice);
    expect(exportBuild).toHaveBeenCalledTimes(EXPORT_COUNT_ON_OPEN);
  });

  it("preserves an error on mount, shares Strict Mode requests, and copies the edited build", async () => {
    const client = await renderWithStartupError();
    const exportBuild = vi.spyOn(client, "exportBuild");
    const writeText = stubClipboardWrite();

    const original = await openPreviewWithShareCode();
    expect(screen.getByRole("alert").textContent).toBe(STARTUP_ERROR);
    expect(exportBuild).toHaveBeenCalledTimes(EXPORT_COUNT_ON_OPEN);
    expect(xmlOf(original)).toContain('level="90"');

    await editAndCopyShareCode("77");
    expect(writeText).toHaveBeenCalledExactlyOnceWith(shareCodeField().value);
    expect(exportBuild).toHaveBeenCalledTimes(EXPORT_COUNT_AFTER_EDIT);
  });

  it("exports fresh code after an edit that committed before its view failed", async () => {
    const client = await renderWithFailingHeaderView();
    expect(xmlOf(await openPreviewWithShareCode())).toContain('level="90"');
    const exportBuild = vi.spyOn(client, "exportBuild");

    editLevel("77");
    await screen.findByText(VIEW_ERROR);
    await vi.waitFor(() => {
      expect(xmlOf(shareCodeField().value)).toContain('level="77"');
    });
    const previewCode = shareCodeField().value;
    await expect(openExportModalShareCode()).resolves.toBe(previewCode);
    expect(exportBuild).toHaveBeenCalledTimes(EXPORT_COUNT_AFTER_EDIT);
  });
});
