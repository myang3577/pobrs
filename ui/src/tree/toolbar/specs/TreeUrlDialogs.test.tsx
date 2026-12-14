// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ExportTreeDialog } from "./ExportTreeDialog";
import { ImportTreeDialog } from "./ImportTreeDialog";
import { createDeferred } from "../../../testing/test-support";

const SAMPLE_URL = "https://www.pathofexile.com/passive-skill-tree/AAAABgED";

async function resolveImportOk(): Promise<undefined> {
  await Promise.resolve();
}

async function openExport(): Promise<void> {
  const onExportUrl = vi.fn<() => Promise<string>>().mockResolvedValue(SAMPLE_URL);
  render(
    <ExportTreeDialog buildRevision={1} onExportUrl={onExportUrl} onClose={vi.fn<() => void>()} />,
  );
  await screen.findByDisplayValue(SAMPLE_URL);
}

function stubClipboard(writeText: (text: string) => Promise<void>): void {
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText },
  });
}

async function clickCopy(): Promise<void> {
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    await Promise.resolve();
  });
}

async function submitImport(url: string): Promise<void> {
  fireEvent.change(screen.getByLabelText("Enter name for this passive tree:"), {
    target: { value: " Plan " },
  });
  fireEvent.change(screen.getByLabelText("Enter passive tree link:"), { target: { value: url } });
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Import" }));
    await Promise.resolve();
  });
}

describe("tree URL dialogs", () => {
  it("exports and copies the passive tree URL", async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
    stubClipboard(writeText);
    await openExport();
    await clickCopy();
    expect(writeText).toHaveBeenCalledWith(SAMPLE_URL);
  });

  it("imports a valid passive tree URL and closes the popup", async () => {
    const onImportUrl = vi
      .fn<(url: string, title: string) => Promise<string | undefined>>()
      .mockImplementation(resolveImportOk);

    const onClose = vi.fn<() => void>();
    render(<ImportTreeDialog onClose={onClose} onImportUrl={onImportUrl} />);
    await submitImport(SAMPLE_URL);

    expect(onImportUrl).toHaveBeenCalledWith(SAMPLE_URL, "Plan");
    expect(onClose).toHaveBeenCalledExactlyOnceWith();
  });

  it("disables blank import and reports invalid tree links", async () => {
    const onImportUrl = vi
      .fn<(url: string, title: string) => Promise<string | undefined>>()
      .mockResolvedValue("invalid passive skill tree URL");

    render(<ImportTreeDialog onClose={vi.fn<() => void>()} onImportUrl={onImportUrl} />);
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Import" }).disabled).toBe(true);
    expect(onImportUrl).not.toHaveBeenCalled();

    await submitImport("https://example.com/bad");
    expect(screen.getByRole("alert").textContent).toContain("invalid passive skill tree URL");
  });

  it("reports a failed clipboard write", async () => {
    const writeText = vi
      .fn<(text: string) => Promise<void>>()
      .mockRejectedValue(new Error("denied"));
    stubClipboard(writeText);
    await openExport();

    await clickCopy();
    expect(writeText).toHaveBeenCalledWith(SAMPLE_URL);
    expect(screen.getByRole("alert").textContent).toBe(
      "Copy failed — select the URL and copy it manually.",
    );
  });

  it("does not show or copy the URL of an older build revision after reopening", async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
    stubClipboard(writeText);
    const newUrl = `${SAMPLE_URL}Bw==`;
    const refetch = createDeferred<string>();
    const onExportUrl = vi
      .fn<() => Promise<string>>()
      .mockResolvedValueOnce(SAMPLE_URL)
      .mockReturnValueOnce(refetch.promise);
    const { rerender } = render(
      <ExportTreeDialog
        onClose={vi.fn<() => void>()}
        buildRevision={1}
        onExportUrl={onExportUrl}
      />,
    );
    await screen.findByDisplayValue(SAMPLE_URL);

    rerender(
      <ExportTreeDialog
        onClose={vi.fn<() => void>()}
        buildRevision={2}
        onExportUrl={onExportUrl}
      />,
    );
    expect(screen.getByLabelText<HTMLInputElement>("Passive tree link:").value).toBe("");

    await act(async () => {
      refetch.resolve(newUrl);
      await Promise.resolve();
    });
    expect(screen.getByLabelText<HTMLInputElement>("Passive tree link:").value).toBe(newUrl);
    await clickCopy();
    expect(writeText).toHaveBeenCalledWith(newUrl);
    expect(writeText).not.toHaveBeenCalledWith(SAMPLE_URL);
  });
});
