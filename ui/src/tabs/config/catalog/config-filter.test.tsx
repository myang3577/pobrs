// Counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  POE1_XML,
  currentBuild,
  importBuild,
  loadData,
  openConfigTab,
  renderApp,
} from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";

async function openConfig(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  await openConfigTab();
  return client;
}

function search(query: string): void {
  fireEvent.change(screen.getByLabelText("Search"), { target: { value: query } });
}

/** The heading and option labels of a section, in order. */
function rowsOf(name: string): readonly (string | null)[] {
  const section = screen.getByText(name).closest("details");
  const rows = section?.querySelectorAll("h4, .config-option") ?? [];
  return [...rows].map((row) => row.textContent);
}

function first(elements: readonly HTMLElement[]): HTMLElement {
  const [element] = elements;
  if (element === undefined) {
    throw new Error("no element");
  }
  return element;
}

function rowOf(label: string): HTMLElement {
  const control = screen.getByLabelText(label);
  return control.closest<HTMLElement>(".config-option") ?? control;
}

describe("headings of the configuration tab", () => {
  it("shows the heading of a skill above its options", async () => {
    const client = await openConfig();
    expect(rowsOf("Skill Options").slice(0, 4)).toStrictEqual([
      "Flicker Strike:",
      "Bypass CD?",
      "Snipe:",
      "Bypass CD?",
    ]);
    fireEvent.click(first(screen.getAllByLabelText("Bypass CD?")));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.config.map(({ name }) => name)).toContain("FlickerStrikeBypassCD");
    });
  });

  it("matches the label of each row, with alternatives", async () => {
    await openConfig();
    search("flicker");
    expect(screen.getByRole("heading", { name: "Flicker Strike:" })).toBeInstanceOf(HTMLElement);
    expect(screen.queryByLabelText("Bypass CD?")).toBeNull();
    search("bypass|added");
    expect(screen.getAllByLabelText("Bypass CD?")).toHaveLength(2);
    expect(screen.getByLabelText("Added Damage?")).toBeInstanceOf(HTMLInputElement);
    expect(screen.queryByRole("heading", { name: "Snipe:" })).toBeNull();
  });
});

describe("search and Show All of the configuration tab", () => {
  it("shows the options that the build does not use with Show All Configurations", async () => {
    await openConfig();
    expect(screen.queryByLabelText("Do you use Brine Charges?")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Show All Configurations" }));
    expect(screen.getByLabelText("Do you use Brine Charges?")).toBeInstanceOf(HTMLInputElement);
    fireEvent.click(screen.getByRole("button", { name: "Hide Ineligible Configurations" }));
    expect(screen.queryByLabelText("Do you use Brine Charges?")).toBeNull();
  });

  it("shows the tooltip of an option on hover", async () => {
    await openConfig();
    expect(screen.queryByRole("tooltip")).toBeNull();
    fireEvent.mouseEnter(rowOf("Do you have Onslaught?"));
    expect(screen.getByRole("tooltip").textContent).toContain(
      "This will enable the Onslaught buff.",
    );
  });

  it("finds options by label and keeps the custom modifiers", async () => {
    await openConfig();
    expect(screen.getByLabelText<HTMLInputElement>("Search").placeholder).toBe("Search");
    search("FRENZY");
    expect(screen.getByLabelText("Do you use Frenzy Charges?")).toBeInstanceOf(HTMLInputElement);
    expect(screen.queryByLabelText("Do you have Onslaught?")).toBeNull();
    expect(screen.getByLabelText("Custom modifier lines")).toBeInstanceOf(HTMLTextAreaElement);
  });

  it("shows the clear button only while the search has text", async () => {
    await openConfig();
    expect(screen.queryByRole("button", { name: "Clear search" })).toBeNull();
    search("frenzy");
    fireEvent.click(screen.getByRole("button", { name: "Clear search" }));
    expect(screen.getByLabelText<HTMLInputElement>("Search").value).toBe("");
    expect(screen.getByLabelText("Do you have Onslaught?")).toBeInstanceOf(HTMLInputElement);
  });

  it("focuses the search with Ctrl+F", async () => {
    await openConfig();
    fireEvent.keyDown(document, { ctrlKey: true, key: "f" });
    expect(document.activeElement).toBe(screen.getByLabelText("Search"));
  });

  it("opens a collapsed section while a search is active", async () => {
    await openConfig();
    const summary = screen.getByText("When In Combat");
    const section = summary.closest("details");
    fireEvent.click(summary);
    expect(section?.open).toBe(false);
    search("frenzy");
    expect(section?.open).toBe(true);
    search("");
    expect(section?.open).toBe(false);
  });

  it("keeps a collapse made while a search is active for when the search is cleared", async () => {
    await openConfig();
    const summary = screen.getByText("When In Combat");
    const section = summary.closest("details");
    search("frenzy");
    fireEvent.click(summary);
    expect(section?.open).toBe(true);
    search("");
    expect(section?.open).toBe(false);
  });

  it("keeps an expansion made while a search is active for when the search is cleared", async () => {
    await openConfig();
    const summary = screen.getByText("When In Combat");
    fireEvent.click(summary);
    search("frenzy");
    fireEvent.click(summary);
    search("");
    expect(summary.closest("details")?.open).toBe(true);
  });
});
