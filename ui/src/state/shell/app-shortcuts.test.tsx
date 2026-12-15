// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../testing/test-support";

function press(code: string, key: string, modifiers: Partial<KeyboardEventInit> = {}): void {
  fireEvent.keyDown(document.body, { code, ctrlKey: true, key, ...modifiers });
}

function selectedTab(): string | undefined {
  const selected = screen
    .getAllByRole("tab")
    .find((tab) => tab.getAttribute("aria-selected") === "true");
  return selected?.textContent ?? undefined;
}

describe("keys of the build view", () => {
  it("opens the tabs of Ctrl+1 to Ctrl+7 and the import box of Ctrl+I", async () => {
    await renderLoadedPoe1();
    const tabs = {
      1: "Tree",
      2: "Skills",
      3: "Items",
      4: "Calcs",
      5: "Configuration",
      6: "Notes",
      7: "Party",
    };
    for (const [number, tab] of Object.entries(tabs)) {
      press(`Digit${number}`, number);
      expect(selectedTab()).toBe(tab);
    }
    press("Digit2", "2", { ctrlKey: false, metaKey: true });
    expect(selectedTab()).toBe("Skills");

    press("KeyI", "i");
    expect(selectedTab()).toBe("Import/Export Build");
    expect(document.activeElement).toBe(
      screen.getByLabelText("To import a build, enter URL or code here:"),
    );
  });

  it("closes the build with Ctrl+W after the question about unsaved changes", async () => {
    await renderLoadedPoe1();
    openTab("Notes");
    fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Dirty" } });
    await screen.findByText("Unsaved changes");

    press("KeyW", "w", { ctrlKey: false, metaKey: true });
    expect(screen.queryByRole("dialog")).toBeNull();

    press("KeyW", "w");
    const question = await screen.findByRole("dialog", { name: "Save changes" });
    fireEvent.click(within(question).getByRole("button", { name: "Don't Save" }));
    const builds = await screen.findByRole("dialog", { name: "Saved builds" });
    expect(builds).toBeInstanceOf(HTMLElement);
    expect(screen.getByText("Unnamed build")).toBeInstanceOf(HTMLElement);
  });
});
