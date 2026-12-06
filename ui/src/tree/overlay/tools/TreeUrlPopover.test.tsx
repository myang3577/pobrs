// Test bodies read as one sequence of user steps.

import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { TreeUrlPopover } from "./TreeUrlPopover";

const SAMPLE_URL = "https://www.pathofexile.com/passive-skill-tree/AAAABgED";

async function resolveImportOk(): Promise<undefined> {
  await Promise.resolve();
}

async function openPopover(
  onImportUrl: (url: string) => Promise<string | undefined>,
): Promise<void> {
  const onExportUrl = vi.fn<() => Promise<string>>().mockResolvedValue(SAMPLE_URL);
  render(<TreeUrlPopover buildRevision={1} onExportUrl={onExportUrl} onImportUrl={onImportUrl} />);
  fireEvent.click(screen.getByRole("button", { name: "Tree URL" }));
  await screen.findByDisplayValue(SAMPLE_URL);
}

async function submitImport(url: string): Promise<void> {
  fireEvent.change(screen.getByLabelText("Import tree URL"), { target: { value: url } });
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Import" }));
    await Promise.resolve();
  });
}

describe(TreeUrlPopover, () => {
  it("exports and copies the passive tree URL with feedback", async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    const onImportUrl = vi
      .fn<(url: string) => Promise<string | undefined>>()
      .mockImplementation(resolveImportOk);

    await openPopover(onImportUrl);

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Copy Tree URL" }));
      await Promise.resolve();
    });
    expect(writeText).toHaveBeenCalledWith(SAMPLE_URL);
    expect(screen.getByRole("button", { name: "Copied" })).toBeDefined();
  });

  it("imports a valid passive tree URL and shows status", async () => {
    const onImportUrl = vi
      .fn<(url: string) => Promise<string | undefined>>()
      .mockImplementation(resolveImportOk);

    await openPopover(onImportUrl);
    await submitImport(SAMPLE_URL);

    expect(onImportUrl).toHaveBeenCalledWith(SAMPLE_URL);
    expect(screen.getByRole("status").textContent).toContain("Imported passive tree URL.");
  });

  it("displays an inline error on empty or invalid tree URL import", async () => {
    const onImportUrl = vi
      .fn<(url: string) => Promise<string | undefined>>()
      .mockResolvedValue("invalid passive skill tree URL");

    await openPopover(onImportUrl);

    fireEvent.click(screen.getByRole("button", { name: "Import" }));
    expect(screen.getByRole("alert").textContent).toContain("Enter a passive skill tree URL.");
    expect(onImportUrl).not.toHaveBeenCalled();

    await submitImport("https://example.com/bad");
    expect(screen.getByRole("alert").textContent).toContain("invalid passive skill tree URL");
  });
});
