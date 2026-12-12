// The Party tab of the mock backend. It keeps the text of the boxes; it has no calculation.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { PartyBoxView, PartyEdit, PartyView } from "../../types/config";
import type { BuildView } from "../../types";

const BOXES: readonly (readonly [string, string])[] = [
  ["PartyMemberStats", "Party Member Stats"],
  ["Aura", "Auras"],
  ["Curse", "Curses"],
  ["Warcry Skills", "Warcry Skills"],
  ["Link Skills", "Link Skills"],
  ["EnemyConditions", "Enemy Conditions"],
  ["EnemyMods", "Enemy Modifiers"],
];

const DESTINATIONS = [
  "All",
  "Party Member Stats",
  "Aura",
  "Curse",
  "Warcry Skills",
  "Link Skills",
  "EnemyConditions",
  "EnemyMods",
];

/** The Party tab of a build without party buffs. */
function emptyParty(): PartyView {
  return {
    append: false,
    boxes: BOXES.map(([name, label]) => ({ label, name, summary: [], text: "" })),
    destination: "All",
    destinations: DESTINATIONS,
    effects_enabled: true,
    show_advanced_tools: false,
  };
}

/** Whether the destination `destination` includes the box `name`. */
function includes(destination: string, name: string): boolean {
  if (name === "PartyMemberStats") {
    return destination === "All" || destination === "Party Member Stats";
  }
  return destination === "All" || destination === name;
}

/** The `<ExportedBuffs>` texts of an exported build, by box name. */
function exportedBuffs(xml: string): ReadonlyMap<string, string> {
  const doc = new DOMParser().parseFromString(xml, "application/xml");
  const entries = [...doc.querySelectorAll("Party > ExportedBuffs")].map(
    (node) => [node.getAttribute("name") ?? "", (node.textContent ?? "").trim()] as const,
  );
  return new Map(entries);
}

function joined(kept: string, added: string): string {
  if (kept === "") {
    return added;
  }
  return `${kept}\n${added}`;
}

function importInto(party: PartyView, input: string): readonly PartyBoxView[] {
  if (!input.trim().startsWith("<")) {
    throw new Error("the mock backend imports party buffs from XML only");
  }
  const imported = exportedBuffs(input);
  return party.boxes.map((entry) => {
    if (!includes(party.destination, entry.name)) {
      return entry;
    }
    const added = imported.get(entry.name) ?? "";
    if (party.append) {
      return { ...entry, text: joined(entry.text, added) };
    }
    return { ...entry, text: added };
  });
}

function withText(party: PartyView, name: string, text: string): PartyView {
  return {
    ...party,
    boxes: party.boxes.map((entry) => {
      if (entry.name === name) {
        return { ...entry, text };
      }
      return entry;
    }),
  };
}

function cleared(party: PartyView): PartyView {
  return {
    ...party,
    boxes: party.boxes.map((entry) => {
      if (includes(party.destination, entry.name)) {
        return { ...entry, text: "" };
      }
      return entry;
    }),
  };
}

/** An edit of the settings of the tab, or `undefined` for an edit of the boxes. */
function editSettings(party: PartyView, edit: PartyEdit): PartyView | undefined {
  if (edit.type === "destination") {
    return { ...party, destination: edit.destination };
  }
  if (edit.type === "append") {
    return { ...party, append: edit.value };
  }
  if (edit.type === "showAdvancedTools") {
    return { ...party, show_advanced_tools: edit.value };
  }
  if (edit.type === "effects") {
    return { ...party, effects_enabled: edit.enabled };
  }
  return undefined;
}

function editPartyView(party: PartyView, edit: PartyEdit): PartyView {
  if (edit.type === "text") {
    return withText(party, edit.name, edit.text);
  }
  if (edit.type === "import") {
    return { ...party, boxes: importInto(party, edit.input), effects_enabled: true };
  }
  if (edit.type === "clear") {
    return cleared(party);
  }
  return editSettings(party, edit) ?? party;
}

/** A line of the Aura box that gives maximum Life, such as `50|Skill:X|Life|BASE|-|-|-`. */
const LIFE_LINE = /^(?<value>-?\d+)\|[^|]*\|Life\|BASE\|/u;

/** The life that the party auras give in the mock: the sum of the `Life` `BASE` lines. */
function partyLife(build: BuildView): number {
  if (!build.party.effects_enabled) {
    return 0;
  }
  const aura = build.party.boxes.find((entry) => entry.name === "Aura")?.text ?? "";
  return aura
    .split("\n")
    .map((line) => Number(LIFE_LINE.exec(line)?.groups?.["value"] ?? "0"))
    .reduce((sum, value) => sum + value, 0);
}

/** Applies an edit of the Party tab to a mock build. */
function editParty(build: BuildView, edit: PartyEdit): BuildView {
  if (edit.type === "exportSupport") {
    return { ...build, export_party: edit.value };
  }
  return { ...build, party: editPartyView(build.party, edit) };
}

export { editParty, emptyParty, partyLife };
