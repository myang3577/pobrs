// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, importBuild, openTab, renderApp } from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";

const SUPPORT = `<PathOfBuilding><Party><ExportedBuffs name="Aura">Vitality
150
50|Skill:Vitality|Life|INC|-|-|type=GlobalEffect/effectType=Aura
---</ExportedBuffs><ExportedBuffs name="Curse">--- Curse Limit ---
1</ExportedBuffs></Party></PathOfBuilding>`;

async function openParty(): Promise<IpcClient> {
  const client = await renderApp();
  await importBuild(POE1_XML);
  openTab("Party");
  return client;
}

async function auraText(client: IpcClient): Promise<string | undefined> {
  const build = await client.getBuildView();
  return build?.party.boxes.find((entry) => entry.name === "Aura")?.text;
}

describe("party tab", () => {
  it("imports the buffs of a party member into the boxes", async () => {
    const client = await openParty();
    const spy = vi.spyOn(client, "editParty");
    const box = screen.getByLabelText("Enter a build code/URL below:");
    const importButton = screen.getByRole<HTMLButtonElement>("button", { name: "Import" });
    fireEvent.change(box, { target: { value: "x" } });
    await screen.findByText("Invalid input");
    expect(importButton.disabled).toBe(true);

    fireEvent.change(box, { target: { value: SUPPORT } });
    await screen.findByText("XML is valid");
    fireEvent.keyDown(box, { key: "Enter" });
    await vi.waitFor(async () => {
      await expect(auraText(client)).resolves.toMatch(/^Vitality\n150/u);
    });
    expect(spy).toHaveBeenCalledWith({ input: SUPPORT, type: "import" });
    // As upstream, the box keeps the text.
    expect(box).toHaveProperty("value", SUPPORT);
  });

  it("downloads the build of a link at once", async () => {
    const client = await openParty();
    const download = vi.spyOn(client, "downloadBuildLink").mockResolvedValue(SUPPORT);
    fireEvent.change(screen.getByLabelText("Enter a build code/URL below:"), {
      target: { value: "https://pobb.in/abc" },
    });
    await screen.findByText("URL is valid (pobb.in)");
    fireEvent.click(screen.getByRole("button", { name: "Import" }));
    await vi.waitFor(async () => {
      await expect(auraText(client)).resolves.toMatch(/^Vitality/u);
    });
    expect(download).toHaveBeenCalledExactlyOnceWith("https://pobb.in/abc");
  });

  it("puts the boxes in the columns of upstream", async () => {
    await openParty();
    const columns = [...document.querySelectorAll(".party-column")];
    const labels = columns.map((column) =>
      [...column.querySelectorAll(".party-box h3")].map((heading) => heading.textContent),
    );
    expect(labels).toStrictEqual([
      ["Auras", "Warcry Skills", "Link Skills"],
      ["Party Member Stats", "Enemy Conditions", "Enemy Modifiers", "Curses"],
    ]);
    for (const name of ["Append", "Show Advanced Info"]) {
      const box = screen.getByLabelText<HTMLInputElement>(name);
      const label = box.closest("label");
      expect(label?.classList.contains("check")).toBe(true);
      expect(label?.firstChild?.textContent?.trim()).toBe(name);
      expect(label?.lastElementChild).toBe(box);
    }
  });

  it("lets the box with the focus fill its column in the advanced view", async () => {
    await openParty();
    fireEvent.click(screen.getByLabelText("Show Advanced Info"));
    const auras = await screen.findByRole("region", { name: "Auras" });
    const warcries = screen.getByRole("region", { name: "Warcry Skills" });
    const curses = screen.getByRole("region", { name: "Curses" });
    expect(auras.dataset["grows"]).toBe("true");
    expect(curses.dataset["grows"]).toBe("true");
    fireEvent.focus(within(warcries).getByRole("textbox"));
    expect(auras.dataset["grows"]).toBe("false");
    expect(warcries.dataset["grows"]).toBe("true");
    expect(curses.dataset["grows"]).toBe("true");
  });

  it("edits a box in the advanced view when it loses the focus", async () => {
    const client = await openParty();
    fireEvent.click(screen.getByLabelText("Show Advanced Info"));
    const box = await screen.findByRole("textbox", { name: "Auras" });
    fireEvent.change(box, { target: { value: "Haste\n100" } });
    await expect(auraText(client)).resolves.toBe("");
    fireEvent.blur(box);
    await vi.waitFor(async () => {
      await expect(auraText(client)).resolves.toBe("Haste\n100");
    });
  });

  it("disables and rebuilds the party effects", async () => {
    const client = await openParty();
    const spy = vi.spyOn(client, "editParty");
    fireEvent.click(screen.getByRole("button", { name: "Disable Party Effects" }));
    await vi.waitFor(async () => {
      const build = await client.getBuildView();
      expect(build?.party.effects_enabled).toBe(false);
    });
    // As upstream, the button stays on.
    fireEvent.click(screen.getByRole("button", { name: "Disable Party Effects" }));
    fireEvent.click(screen.getByRole("button", { name: "Rebuild All" }));
    await vi.waitFor(() => {
      expect(spy.mock.calls.flat()).toStrictEqual([
        { enabled: false, type: "effects" },
        { enabled: false, type: "effects" },
        { enabled: true, type: "effects" },
      ]);
    });
  });

  it("sends the destination and the append choice", async () => {
    const client = await openParty();
    fireEvent.change(screen.getByLabelText("Destination"), { target: { value: "Curse" } });
    fireEvent.click(screen.getByLabelText("Append"));
    await vi.waitFor(async () => {
      const build = await client.getBuildView();
      expect(build?.party.destination).toBe("Curse");
      expect(build?.party.append).toBe(true);
    });
  });

  it("turns on Export Support in the Import/Export tab", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    openTab("Import/Export Build");
    const box = screen.getByLabelText("Export Support");
    expect(box).toHaveProperty("checked", false);
    fireEvent.click(box);
    await vi.waitFor(async () => {
      const build = await client.getBuildView();
      expect(build?.export_party).toBe(true);
    });
    await vi.waitFor(() => {
      expect(screen.getByLabelText("Export Support")).toHaveProperty("checked", true);
    });
  });
});
