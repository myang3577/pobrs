// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

import {
  POE1_XML,
  currentBuild,
  importBuild,
  loadData,
  openConfigTab,
  renderApp,
} from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";

async function mountCustomModsTab(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  await openConfigTab();
  return client;
}

function headerSummary(block: HTMLElement): readonly string[] {
  const header = block.querySelector(".custom-mod-header");
  return [...(header?.children ?? [])].map((child) => `${child.tagName}:${child.textContent}`);
}

function requireParent(element: HTMLElement): HTMLElement {
  const { parentElement } = element;
  if (parentElement === null) {
    throw new Error("missing parent element");
  }
  return parentElement;
}

describe("custom Modifiers section", () => {
  it("renders as a collapsible section inside .config-sections that opens during search", async () => {
    await mountCustomModsTab();
    const summary = screen.getByText("Custom Modifiers");
    const section = summary.closest("details");
    expect([
      section?.classList.contains("config-section"),
      section?.closest(".config-sections") !== null,
      section?.open,
    ]).toStrictEqual([true, true, true]);

    // Collapsing hides the section; searching temporarily opens it and clearing restores it.
    fireEvent.click(summary);
    expect(section?.open).toBe(false);
    fireEvent.change(screen.getByLabelText("Search"), { target: { value: "frenzy" } });
    expect(section?.open).toBe(true);
    fireEvent.change(screen.getByLabelText("Search"), { target: { value: "" } });
    expect(section?.open).toBe(false);
  });

  it("uses upstream control order without Apply button, draft badge, or placeholders", async () => {
    await mountCustomModsTab();
    const addGroup = screen.getByRole("button", { name: "Add Mod Group" });
    const firstBlock = screen.getByTestId("custom-mod-block-0");
    const titleInput = screen.getByLabelText<HTMLInputElement>("Group 1 title");
    expect(
      Boolean(addGroup.compareDocumentPosition(firstBlock) & Node.DOCUMENT_POSITION_FOLLOWING),
    ).toBe(true);
    expect([
      Boolean(screen.queryByRole("button", { name: "Apply modifiers" })),
      Boolean(screen.queryByText("Unsaved draft")),
      titleInput.placeholder,
    ]).toStrictEqual([false, false, ""]);
    expect(headerSummary(firstBlock)).toStrictEqual([
      "BUTTON:X",
      "INPUT:",
      "BUTTON:Add Mod",
      "SPAN:",
    ]);
  });

  it("highlights supported and unsupported lines individually", async () => {
    await mountCustomModsTab();
    fireEvent.change(screen.getByLabelText("Default modifiers"), {
      target: { value: "+50 to maximum Life\nnot a valid modifier\n^x8888FF+20 to Strength" },
    });

    await vi.waitFor(() => {
      const lines = [...document.querySelectorAll<HTMLElement>(".custom-mod-line")];
      expect(lines.map((line) => line.dataset["status"])).toStrictEqual([
        "supported",
        "unsupported",
        "supported",
      ]);
    });
  });

  it("shows stat diff tooltip on hover of the enable checkbox", async () => {
    const client = await mountCustomModsTab();
    fireEvent.change(screen.getByLabelText("Default modifiers"), {
      target: { value: "+50 to maximum Life" },
    });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.stats["Life"]).toBe(4260);
    });

    const enableWrap = requireParent(screen.getByRole("checkbox", { name: "Enable Default" }));
    fireEvent.mouseEnter(enableWrap);
    const disableTip = await screen.findByRole("tooltip");
    expect(disableTip.textContent).toContain("Disabling this group will give you:");
    fireEvent.mouseLeave(enableWrap);

    fireEvent.click(screen.getByRole("checkbox", { name: "Enable Default" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.stats["Life"]).toBe(4210);
    });

    fireEvent.mouseEnter(enableWrap);
    const enableTip = await screen.findByRole("tooltip");
    expect(enableTip.textContent).toContain("Enabling this group will give you:");
  });

  it("opens Mod Browser from Add Mod and appends the selected modifier line", async () => {
    const client = await mountCustomModsTab();
    fireEvent.change(screen.getByLabelText("Default modifiers"), {
      target: { value: "+20 to Strength" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add Mod" }));

    const dialog = await screen.findByRole("dialog", { name: "Mod Browser" });
    fireEvent.change(within(dialog).getByLabelText("Search:"), {
      target: { value: "maximum life" },
    });
    fireEvent.click(within(dialog).getByRole("option", { name: "+50 to maximum Life" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Add" }));

    expect(screen.queryByRole("dialog", { name: "Mod Browser" })).toBeNull();
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.custom_mod_blocks).toStrictEqual([
        { enabled: true, text: "+20 to Strength\n+50 to maximum Life", title: "Default" },
      ]);
    });
  });
});
