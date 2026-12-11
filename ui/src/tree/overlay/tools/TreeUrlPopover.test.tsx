// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { TreeUrlPopover } from "./TreeUrlPopover";
import { createDeferred } from "../../../testing/test-support";

const SAMPLE_URL = "https://www.pathofexile.com/passive-skill-tree/AAAABgED";

async function resolveImportOk(): Promise<undefined> {
  await Promise.resolve();
}

async function openPopover(
  onImportUrl: (url: string, title: string) => Promise<string | undefined>,
): Promise<void> {
  const onExportUrl = vi.fn<() => Promise<string>>().mockResolvedValue(SAMPLE_URL);
  render(<TreeUrlPopover buildRevision={1} onExportUrl={onExportUrl} onImportUrl={onImportUrl} />);
  fireEvent.click(screen.getByRole("button", { name: "Tree URL" }));
  await screen.findByDisplayValue(SAMPLE_URL);
}

function stubClipboard(writeText: (text: string) => Promise<void>): void {
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText },
  });
}

function toggleOpen(): void {
  fireEvent.click(screen.getByRole("button", { name: "Tree URL" }));
}

async function clickCopy(): Promise<void> {
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Copy Tree URL" }));
    await Promise.resolve();
  });
}

async function submitImport(url: string): Promise<void> {
  fireEvent.change(screen.getByLabelText("New tree name"), { target: { value: " Plan " } });
  fireEvent.change(screen.getByLabelText("Import tree URL"), { target: { value: url } });
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Import" }));
    await Promise.resolve();
  });
}

describe(TreeUrlPopover, () => {
  it("exports and copies the passive tree URL with feedback", async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
    stubClipboard(writeText);
    const onImportUrl = vi
      .fn<(url: string, title: string) => Promise<string | undefined>>()
      .mockImplementation(resolveImportOk);

    await openPopover(onImportUrl);

    await clickCopy();
    expect(writeText).toHaveBeenCalledWith(SAMPLE_URL);
    expect(screen.getByRole("button", { name: "Copied" })).toBeDefined();
  });

  it("imports a valid passive tree URL and shows status", async () => {
    const onImportUrl = vi
      .fn<(url: string, title: string) => Promise<string | undefined>>()
      .mockImplementation(resolveImportOk);

    await openPopover(onImportUrl);
    await submitImport(SAMPLE_URL);

    expect(onImportUrl).toHaveBeenCalledWith(SAMPLE_URL, "Plan");
    expect(screen.getByRole("status").textContent).toContain(
      "Imported passive tree URL as a new tree spec.",
    );
  });

  it("displays an inline error on empty or invalid tree URL import", async () => {
    const onImportUrl = vi
      .fn<(url: string, title: string) => Promise<string | undefined>>()
      .mockResolvedValue("invalid passive skill tree URL");

    await openPopover(onImportUrl);

    fireEvent.click(screen.getByRole("button", { name: "Import" }));
    expect(screen.getByRole("alert").textContent).toContain(
      "Enter a name and a passive skill tree URL.",
    );
    expect(onImportUrl).not.toHaveBeenCalled();

    await submitImport("https://example.com/bad");
    expect(screen.getByRole("alert").textContent).toContain("invalid passive skill tree URL");
  });

  it("reports a failed clipboard write instead of showing Copied", async () => {
    const writeText = vi
      .fn<(text: string) => Promise<void>>()
      .mockRejectedValue(new Error("denied"));
    stubClipboard(writeText);
    await openPopover(vi.fn<(url: string, title: string) => Promise<string | undefined>>());

    await clickCopy();
    expect(writeText).toHaveBeenCalledWith(SAMPLE_URL);
    expect(screen.queryByRole("button", { name: "Copied" })).toBeNull();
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
    const onImportUrl = vi.fn<(url: string, title: string) => Promise<string | undefined>>();
    const { rerender } = render(
      <TreeUrlPopover buildRevision={1} onExportUrl={onExportUrl} onImportUrl={onImportUrl} />,
    );
    toggleOpen();
    await screen.findByDisplayValue(SAMPLE_URL);
    toggleOpen();

    rerender(
      <TreeUrlPopover buildRevision={2} onExportUrl={onExportUrl} onImportUrl={onImportUrl} />,
    );
    toggleOpen();
    expect(screen.getByLabelText<HTMLInputElement>("Exported tree URL").value).toBe("");

    await act(async () => {
      refetch.resolve(newUrl);
      await Promise.resolve();
    });
    expect(screen.getByLabelText<HTMLInputElement>("Exported tree URL").value).toBe(newUrl);
    await clickCopy();
    expect(writeText).toHaveBeenCalledWith(newUrl);
    expect(writeText).not.toHaveBeenCalledWith(SAMPLE_URL);
  });
});
