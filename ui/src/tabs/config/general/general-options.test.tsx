// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import type { IpcClient } from "../../../backend/types";

async function openLoadedConfig(): Promise<IpcClient> {
  const client = await renderLoadedPoe1();
  openTab("Config");
  return client;
}

function search(query: string): void {
  fireEvent.change(screen.getByLabelText("Search config options"), { target: { value: query } });
}

function addForm(): HTMLElement {
  return screen.getByRole("form", { name: "Add config option" });
}

/** Fills the add form in field order and submits it. The type comes first: it resets the value. */
function fillAddForm(key: string, type = "bool", value = "true"): void {
  const form = addForm();
  fireEvent.change(within(form).getByLabelText("Config key"), { target: { value: key } });
  fireEvent.change(within(form).getByLabelText("Type"), { target: { value: type } });
  fireEvent.change(within(form).getByLabelText("Initial value"), { target: { value } });
  fireEvent.click(within(form).getByRole("button", { name: "Add" }));
}

describe("config search", () => {
  it("shows only the options and sections that match the query", async () => {
    await openLoadedConfig();
    search("FRENZY");

    expect(screen.getByLabelText("Use frenzy charges")).toBeInstanceOf(HTMLInputElement);
    expect(screen.queryByLabelText("Onslaught")).toBeNull();
    expect(screen.queryByLabelText("Bandit quest")).toBeNull();
    expect(screen.queryByRole("group", { name: "Custom modifiers" })).toBeNull();
  });

  it("shows a notice without matches, and Clear shows all options again", async () => {
    await openLoadedConfig();
    search("no such option");
    expect(screen.getByRole("status", { name: "" }).textContent).toBe(
      'No config options match "no such option".',
    );

    fireEvent.click(screen.getByRole("button", { name: "Clear" }));

    expect(screen.getByLabelText<HTMLInputElement>("Search config options").value).toBe("");
    expect(screen.getByLabelText("Onslaught")).toBeInstanceOf(HTMLInputElement);
    expect(screen.queryByText(/No config options match/u)).toBeNull();
  });
});

describe("add config option form", () => {
  it("rejects an empty key and a value that is not a number", async () => {
    const client = await openLoadedConfig();
    const setSpy = vi.spyOn(client, "setConfigInput");

    fillAddForm("");
    expect(within(addForm()).getByRole("alert").textContent).toBe("Enter a config key.");
    fillAddForm("multiplierNearbyEnemies", "number", "4x");
    expect(within(addForm()).getByRole("alert").textContent).toBe("Enter a number.");
    expect(setSpy).not.toHaveBeenCalled();
  });

  it("adds Boolean, Number, and String config inputs", async () => {
    const client = await openLoadedConfig();
    const setSpy = vi.spyOn(client, "setConfigInput");

    fillAddForm(" conditionAtCloseRange ");
    await vi.waitFor(() => {
      expect(setSpy).toHaveBeenLastCalledWith("conditionAtCloseRange", {
        type: "bool",
        value: true,
      });
    });
    fillAddForm("multiplierNearbyEnemies", "number", "4");
    await vi.waitFor(() => {
      expect(setSpy).toHaveBeenLastCalledWith("multiplierNearbyEnemies", {
        type: "number",
        value: 4,
      });
    });
    fillAddForm("note", "text", "hi");

    await vi.waitFor(() => {
      expect(setSpy.mock.calls.map(([name]) => name)).toStrictEqual([
        "conditionAtCloseRange",
        "multiplierNearbyEnemies",
        "note",
      ]);
    });
    expect(setSpy).toHaveBeenLastCalledWith("note", { type: "text", value: "hi" });
    await expect(screen.findByRole("button", { name: "Remove note" })).resolves.toBeInstanceOf(
      HTMLButtonElement,
    );
  });
});
