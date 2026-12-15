// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, importBuild, openTab, renderApp } from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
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
    fireEvent.change(screen.getByLabelText("Build code, link, or XML of a party member"), {
      target: { value: SUPPORT },
    });
    fireEvent.click(screen.getByRole("button", { name: "Import" }));
    await vi.waitFor(async () => {
      await expect(auraText(client)).resolves.toMatch(/^Vitality\n150/u);
    });
    expect(spy).toHaveBeenCalledWith({ input: SUPPORT, type: "import" });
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
    await expect(screen.findByText("The party effects are off.")).resolves.toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: "Rebuild All" }));
    await vi.waitFor(() => {
      expect(screen.queryByText("The party effects are off.")).toBeNull();
    });
    expect(spy.mock.calls.flat()).toStrictEqual([
      { enabled: false, type: "effects" },
      { enabled: true, type: "effects" },
    ]);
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
