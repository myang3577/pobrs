// Test bodies read as one sequence of user steps.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import {
  POE1_XML,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "../../../../testing/test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { looksLikeItemText, writeItemText } from "./item-clipboard";
import type { IpcClient } from "../../../../backend/types";
import type { Mock } from "vitest";

const RING_RAW = "Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength";
const JEWEL_RAW = "Rarity: RARE\nBrood Eye\nCobalt Jewel\n+25 to Strength";

async function openItemsTab(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Items");
  return client;
}

function stubClipboard(): Mock<(text: string) => Promise<void>> {
  const clipboard = { writeText: vi.fn<(text: string) => Promise<void>>().mockResolvedValue() };
  Reflect.defineProperty(navigator, "clipboard", { configurable: true, value: clipboard });
  return clipboard.writeText;
}

function pasteText(target: Element, text: string): void {
  fireEvent.paste(target, { clipboardData: { getData: () => text } });
}

function clipboardStatus(): string | null {
  return screen.getByLabelText("Item clipboard status").textContent;
}

function customItemText(): string {
  return screen.getByLabelText<HTMLTextAreaElement>("Custom item text").value;
}

afterEach(() => {
  Reflect.deleteProperty(navigator, "clipboard");
});

describe("items tab clipboard copy and paste", () => {
  it("detects Path of Exile item text", () => {
    expect(
      [
        "Rarity: RARE\nTitan Cord\nLeather Belt",
        "Item Class: Belts\nRarity: Rare\nTitan Cord",
        "Titan Cord\n--------\nLeather Belt",
        "Titan Cord\r\n--------\r\nLeather Belt",
        "Rarity: RARE",
        "just some\nwords",
      ].map((text) => looksLikeItemText(text)),
    ).toStrictEqual([true, true, true, true, false, false]);
  });

  it("falls back to execCommand copy when navigator.clipboard.writeText rejects", async () => {
    const writeText = vi
      .fn<(text: string) => Promise<void>>()
      .mockRejectedValue(new Error("denied"));
    Reflect.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    const execCommand = vi.fn<(command: string) => boolean>().mockReturnValue(true);
    Reflect.defineProperty(document, "execCommand", { configurable: true, value: execCommand });

    const copied = await writeItemText(RING_RAW);
    expect(copied).toBe(true);
    expect(execCommand).toHaveBeenCalledWith("copy");
    Reflect.deleteProperty(document, "execCommand");
  });

  it("fills the custom item form from a paste outside text fields and picks its slot", async () => {
    await openItemsTab();
    pasteText(document.body, "Rarity: RARE\r\nTitan Cord\r\nLeather Belt\r\n+60 to maximum Life");

    await vi.waitFor(() => {
      expect(customItemText()).toBe("Rarity: RARE\nTitan Cord\nLeather Belt\n+60 to maximum Life");
    });
    expect(screen.getByLabelText<HTMLSelectElement>("Item slot").value).toBe("Belt");
    expect(clipboardStatus()).toBe("Pasted item: Titan Cord");
  });

  it("gives a pasted item what it takes from the equipped item of its slot", async () => {
    const client = await openItemsTab();
    const anointed =
      "Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 1\n{enchant}Allocates Heavy Buffer";
    const migrate = vi.spyOn(client, "migratedItemText").mockResolvedValue(anointed);
    pasteText(document.body, "Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 0");

    await vi.waitFor(() => {
      expect(customItemText()).toBe(anointed);
    });
    expect(migrate).toHaveBeenCalledWith("Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 0");
  });

  it("rejects pasted text that is not an item and keeps native paste in text fields", async () => {
    await openItemsTab();
    pasteText(document.body, "just some\nwords");
    expect(clipboardStatus()).toBe("Pasted text is not a Path of Exile item.");

    pasteText(screen.getByLabelText("Pool item text"), "Rarity: RARE\nTitan Cord\nLeather Belt");
    expect(customItemText()).toBe("");
    expect(clipboardStatus()).toBe("Pasted text is not a Path of Exile item.");
  });

  it("copies the selected equipped item, then the hovered pool item, with Ctrl/Cmd+C", async () => {
    const writeText = stubClipboard();
    await openItemsTab();

    fireEvent.keyDown(document.body, { ctrlKey: true, key: "c" });
    await vi.waitFor(() => {
      expect(writeText).toHaveBeenLastCalledWith(RING_RAW);
    });

    const pool = screen.getByRole("region", { name: "Item and jewel pool" });
    fireEvent.mouseEnter(within(pool).getByRole("button", { name: "Brood Eye — Cobalt Jewel" }));
    fireEvent.keyDown(document.body, { key: "c", metaKey: true });
    await vi.waitFor(() => {
      expect(clipboardStatus()).toBe("Copied item: Brood Eye");
    });
    expect(writeText).toHaveBeenLastCalledWith(JEWEL_RAW);
  });

  it("keeps native copy in text fields", async () => {
    const writeText = stubClipboard();
    await openItemsTab();

    fireEvent.keyDown(screen.getByLabelText("Custom item text"), { ctrlKey: true, key: "c" });
    expect(writeText).not.toHaveBeenCalled();
  });

  it("copies item text with the Copy buttons of the editor and the pool", async () => {
    const writeText = stubClipboard();
    await openItemsTab();

    fireEvent.click(screen.getByRole("button", { name: "Copy Ring 1 item text" }));
    await vi.waitFor(() => {
      expect(writeText).toHaveBeenLastCalledWith(RING_RAW);
    });
    fireEvent.click(
      screen.getByRole("button", { name: "Copy Brood Eye — Cobalt Jewel item text" }),
    );
    await vi.waitFor(() => {
      expect(writeText).toHaveBeenLastCalledWith(JEWEL_RAW);
    });
  });
});
