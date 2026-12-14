import type { Game, ModBrowserEntry } from "../../types";

const SHARED_MODS: readonly ModBrowserEntry[] = [
  { sources: ["Crafted mod", "Item mod"], text: "Adds 10 to 20 Fire Damage to Attacks" },
  { sources: ["Notable Node", "Item mod"], text: "10% increased Attack Speed" },
  { sources: ["Notable Node"], text: "15% increased Critical Strike Chance" },
  { sources: ["Item mod", "Veiled mod"], text: "+25% to Critical Strike Multiplier" },
  { sources: ["Item mod", "Notable Node"], text: "20% increased Fire Damage" },
  { sources: ["Normal Node", "Item mod"], text: "+20 to Dexterity" },
  { sources: ["Normal Node", "Item mod"], text: "+20 to Intelligence" },
  { sources: ["Item mod", "Mastery Node", "Notable Node"], text: "+50 to maximum Life" },
  { sources: ["Item mod", "Notable Node"], text: "+30 to maximum Mana" },
  { sources: ["Crafted mod", "Item mod"], text: "+20% to Fire Resistance" },
  { sources: ["Normal Node", "Item mod"], text: "+20 to Strength" },
];

const POE1_ONLY_MODS: readonly ModBrowserEntry[] = [
  { sources: ["Mastery Node"], text: "10% more Maximum Life" },
  { sources: ["Keystone Node"], text: "You have Onslaught" },
];

const POE2_ONLY_MODS: readonly ModBrowserEntry[] = [
  { sources: ["Item mod", "Notable Node"], text: "+30 to Spirit" },
  { sources: ["Notable Node"], text: "15% increased Skill Speed" },
];

const ESCAPE_CODE = /\^(?:x[0-9a-f]{6}|[0-9])/giu;
const SUPPORTED_MOD_PATTERN =
  /^(?:[+-]?\d+(?:\.\d+)?%?\s+(?:to|increased|reduced|more|less)\s+\S|adds\s+\d+|you\s+have\s+\S|gain\s+\S|regenerate\s+\S|nearby\s+\S|minions\s+have\s+\S|hits\s+can't\s+be\s+evaded)/iu;

/** Removes PoB colour escapes (`^7`, `^xRRGGBB`) and surrounding whitespace. */
function stripEscapes(line: string): string {
  return line.replaceAll(ESCAPE_CODE, "").trim();
}

/** Mock catalog of supported modifiers for the Mod Browser popup. */
function mockModBrowserEntries(game: Game): readonly ModBrowserEntry[] {
  if (game === "poe1") {
    return [...SHARED_MODS, ...POE1_ONLY_MODS];
  }
  return [...SHARED_MODS, ...POE2_ONLY_MODS];
}

/** Mock check matching standard Path of Exile modifier lines after stripping colour escapes. */
function mockCheckCustomModLines(lines: readonly string[]): readonly boolean[] {
  return lines.map((line) => {
    const stripped = stripEscapes(line);
    if (stripped === "" || stripped.startsWith("#") || stripped.startsWith("//")) {
      return false;
    }
    return SUPPORTED_MOD_PATTERN.test(stripped);
  });
}

export { mockCheckCustomModLines, mockModBrowserEntries };
