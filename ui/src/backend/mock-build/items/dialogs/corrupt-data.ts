// Static mock corruption modifier pools for PoE 1 and PoE 2 demo dialogs.

import type { CorruptModOption } from "../../../types";

const MOCK_CORRUPT_POE1: readonly CorruptModOption[] = [
  {
    affix_type: "corrupted",
    group: "IncreasedLife",
    id: "MockCorruptLife",
    label: "+(20-30) to maximum Life",
    level: 1,
    lines: ["+(20-30) to maximum Life"],
  },
  {
    affix_type: "corrupted",
    group: "AllResistances",
    id: "MockCorruptRes",
    label: "+10% to all Elemental Resistances",
    level: 1,
    lines: ["+10% to all Elemental Resistances"],
  },
  {
    affix_type: "corrupted",
    group: "Strength",
    id: "MockCorruptStr",
    label: "+20 to Strength",
    level: 1,
    lines: ["+20 to Strength"],
  },
];

const MOCK_SCOURGE_UP: readonly CorruptModOption[] = [
  {
    affix_type: "scourge_upside",
    group: "ScourgeStr",
    id: "MockScourgeUpStr",
    label: "+18 to Strength",
    level: 1,
    lines: ["+18 to Strength"],
  },
  {
    affix_type: "scourge_upside",
    group: "ScourgeLife",
    id: "MockScourgeUpLife",
    label: "+24 to maximum Life",
    level: 1,
    lines: ["+24 to maximum Life"],
  },
];

const MOCK_SCOURGE_DOWN: readonly CorruptModOption[] = [
  {
    affix_type: "scourge_downside",
    group: "ScourgeNegFire",
    id: "MockScourgeDownFire",
    label: "-15% to Fire Resistance",
    level: 1,
    lines: ["-15% to Fire Resistance"],
  },
  {
    affix_type: "scourge_downside",
    group: "ScourgeNegCold",
    id: "MockScourgeDownCold",
    label: "-15% to Cold Resistance",
    level: 1,
    lines: ["-15% to Cold Resistance"],
  },
];

const MOCK_GLIMPSE_MODS: readonly CorruptModOption[] = [
  {
    affix_type: "corrupted",
    group: "GlimpseGems",
    id: "MockGlimpseGems",
    label: "+1 to Level of Socketed Gems",
    level: 1,
    lines: ["+1 to Level of Socketed Gems"],
  },
];

const MOCK_CORRUPT_POE2: readonly CorruptModOption[] = [
  {
    affix_type: "corrupted",
    group: "Poe2Spirit",
    id: "MockPoe2CorruptSpirit",
    label: "+10 to Spirit",
    level: 1,
    lines: ["+10 to Spirit"],
  },
  {
    affix_type: "corrupted",
    group: "Poe2Life",
    id: "MockPoe2CorruptLife",
    label: "+25 to maximum Life",
    level: 1,
    lines: ["+25 to maximum Life"],
  },
];

const ALL_CORRUPT_MODS: readonly CorruptModOption[] = [
  ...MOCK_CORRUPT_POE1,
  ...MOCK_SCOURGE_UP,
  ...MOCK_SCOURGE_DOWN,
  ...MOCK_GLIMPSE_MODS,
  ...MOCK_CORRUPT_POE2,
];

export {
  ALL_CORRUPT_MODS,
  MOCK_CORRUPT_POE1,
  MOCK_CORRUPT_POE2,
  MOCK_GLIMPSE_MODS,
  MOCK_SCOURGE_DOWN,
  MOCK_SCOURGE_UP,
};
