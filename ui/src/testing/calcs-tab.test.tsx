import { POE1_XML, POE2_XML, evaluatedBuild, statValues } from "./test-support";
import { describe, expect, it } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { CalcsTab } from "../tabs/CalcsTab";
import { createElement } from "react";

async function renderCalcs(xml: string): Promise<void> {
  render(createElement(CalcsTab, { build: await evaluatedBuild(xml) }));
}

function cardValues(name: string): Record<string, string> {
  return statValues(screen.getByRole("region", { name: `${name} card` }));
}

function statNames(): string[] {
  const region = screen.getByRole("region", { name: "All Calculated Stats" });
  return [...region.querySelectorAll("tbody tr td:first-child")].map(
    (cell) => cell.textContent ?? "",
  );
}

describe("calcs tab", () => {
  it("shows the skill offence card", async () => {
    await renderCalcs(POE1_XML);

    expect(cardValues("Skill Offence")).toMatchObject({
      "Crit Multiplier": "250%",
      "Full DPS": "125,430.5",
      "Hit Chance": "100%",
      "Ignite DPS": "3,200.0",
      Speed: "6.00",
      "Total DPS": "125,430.5",
    });
  });

  it("shows the defence and survivability cards", async () => {
    await renderCalcs(POE1_XML);
    const defence = cardValues("Defence and Mitigation");

    expect(defence).toMatchObject({
      Armour: "15,200",
      "Fire Resistance": "75% (+12%)",
      "Spell Block Chance": "20%",
    });
    expect(defence).not.toHaveProperty("Spirit");
    expect(cardValues("Survivability and EHP")).toMatchObject({
      "Chaos Max Hit": "8,500",
      "Life Regeneration": "85.4",
      "Total EHP": "31,250",
    });
  });

  it("adapts the cards to PoE 2", async () => {
    await renderCalcs(POE2_XML);
    const defence = cardValues("Defence and Mitigation");

    expect(defence).toMatchObject({ "Deflect Chance": "12%", Spirit: "100 (40 unreserved)" });
    expect(defence).not.toHaveProperty("Spell Block Chance");
  });

  it("filters the raw stat inspector and keeps the cards", async () => {
    await renderCalcs(POE1_XML);
    const inspector = within(screen.getByRole("region", { name: "All Calculated Stats" }));

    fireEvent.change(inspector.getByLabelText("Search stats"), { target: { value: "overcap" } });
    expect(inspector.getByText("FireResistOverCap")).toBeInstanceOf(HTMLElement);
    expect(inspector.queryByText("TotalDPS")).toBeNull();
    expect(inspector.getByText("1 rows")).toBeInstanceOf(HTMLElement);
    expect(cardValues("Skill Offence")).toHaveProperty("Total DPS");
  });

  it("searches all calculated stats case-insensitively with formatted values", async () => {
    await renderCalcs(POE1_XML);
    const inspector = within(screen.getByRole("region", { name: "All Calculated Stats" }));
    const search = inspector.getByLabelText("Search stats");

    expect(statNames()).toStrictEqual(
      statNames().toSorted((left, right) => left.localeCompare(right)),
    );
    fireEvent.change(search, { target: { value: "TOTALehp" } });
    expect(inspector.getByText("TotalEHP").closest("tr")?.textContent).toContain("31,250");
    expect(statNames()).toStrictEqual(["TotalEHP"]);

    fireEvent.change(search, { target: { value: "no-such-stat" } });
    expect(inspector.getByText("0 rows")).toBeInstanceOf(HTMLElement);
  });

  it("shows no cards without a build", () => {
    render(createElement(CalcsTab, { build: undefined }));

    expect(screen.queryByRole("region", { name: /card$/u })).toBeNull();
    expect(screen.getByText("0 rows")).toBeInstanceOf(HTMLElement);
  });
});
