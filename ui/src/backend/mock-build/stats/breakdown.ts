// Demo breakdown fixtures mirror Rust StatBreakdown payloads, including null for Option::None.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BreakdownComponent,
  BreakdownEntry,
  BuildView,
  Game,
  StatBreakdown,
} from "../../types";

// Keep these lists aligned with `SUPPORTED_BREAKDOWN_STATS` in
// `crates/pob-poe1/src/calc/breakdown/mod.rs` and `crates/pob-poe2/src/calc/breakdown/mod.rs`.
const SHARED_BREAKDOWN_STATS: readonly string[] = [
  "Str",
  "Dex",
  "Int",
  "Life",
  "Mana",
  "EnergyShield",
  "Armour",
  "Evasion",
  "Ward",
  "FireResist",
  "ColdResist",
  "LightningResist",
  "ChaosResist",
  "BlockChance",
  "MovementSpeedMod",
  "Speed",
  "CritChance",
  "CritMultiplier",
  "Accuracy",
  "AverageDamage",
  "TotalDPS",
  "HitChance",
  "AccuracyHitChance",
  "AverageHit",
  "CombinedDPS",
  "FullDPS",
  "TotalDotDPS",
  "IgniteDPS",
  "BleedDPS",
  "PoisonDPS",
  "SpellBlockChance",
  "SpellSuppressionChance",
  "PhysicalDamageReduction",
  "MeleeEvadeChance",
  "EffectiveMovementSpeedMod",
  "TotalEHP",
  "PhysicalMaximumHitTaken",
  "FireMaximumHitTaken",
  "ColdMaximumHitTaken",
  "LightningMaximumHitTaken",
  "ChaosMaximumHitTaken",
  "LifeRegen",
  "ManaRegen",
  "EnergyShieldRegen",
  "LifeRecharge",
  "EnergyShieldRecharge",
];

const POE1_BREAKDOWN_STATS: readonly string[] = [
  ...SHARED_BREAKDOWN_STATS,
  "TotalPoisonDPS",
  "ImpaleDPS",
];

const POE2_BREAKDOWN_STATS: readonly string[] = [
  ...SHARED_BREAKDOWN_STATS,
  "Spirit",
  "DeflectChance",
  "LifeLeechGainRate",
  "ManaLeechGainRate",
  "EnergyShieldLeechGainRate",
];

/** Returns the supported breakdown stat keys for the game, matching the Rust engines. */
function supportedBreakdownStatsForGame(game: Game): readonly string[] {
  if (game === "poe2") {
    return POE2_BREAKDOWN_STATS;
  }
  return POE1_BREAKDOWN_STATS;
}

function firstItemSource(build: BuildView): string {
  const [first] = build.items;
  if (first === undefined) {
    return "Item:Starter Gear";
  }
  return `Item:${first.title}`;
}

function lifeBreakdown(build: BuildView, finalValue: number): StatBreakdown {
  if (build.flags["ChaosInoculation"] === true) {
    return {
      base_total: 0,
      entries: [
        {
          mod_name: "Life",
          mod_type: "OVERRIDE",
          primary: true,
          source: "Chaos Inoculation",
          value: 1,
        },
      ],
      final_value: 1,
      inc_total: 0,
      more_mult: 1,
      override_value: 1,
      post_scaling_total: 0,
      stat_key: "Life",
    };
  }
  const levelBase = 38 + build.level * 12;
  const itemBase = 80;
  const treeInc = 40 + build.allocated_nodes.length * 8;
  const entries: BreakdownEntry[] = [
    { mod_name: "Life", mod_type: "BASE", primary: true, source: "Base", value: levelBase },
    {
      mod_name: "Life",
      mod_type: "BASE",
      primary: true,
      source: firstItemSource(build),
      value: itemBase,
    },
    {
      mod_name: "Life",
      mod_type: "INC",
      primary: true,
      source: "Tree:Heart of the Warrior",
      value: treeInc,
    },
    {
      mod_name: "Life",
      mod_type: "MORE",
      primary: true,
      source: "Config:Custom",
      value: 10,
    },
  ];
  return {
    base_total: levelBase + itemBase,
    entries,
    final_value: finalValue,
    inc_total: treeInc,
    more_mult: 1.1,
    override_value: null,
    post_scaling_total: 0,
    stat_key: "Life",
  };
}

function resistBreakdown(build: BuildView, stat: string, finalValue: number): StatBreakdown {
  const capKey = `${stat}Max`;
  const entries: BreakdownEntry[] = [
    {
      mod_name: stat,
      mod_type: "BASE",
      primary: true,
      source: firstItemSource(build),
      value: 45,
    },
    {
      mod_name: "ElementalResist",
      mod_type: "BASE",
      primary: true,
      source: "Tree:Diamond Skin",
      value: 30,
    },
    {
      mod_name: capKey,
      mod_type: "BASE",
      primary: false,
      source: "Base",
      value: 75,
    },
  ];
  return {
    base_total: 75,
    entries,
    final_value: finalValue,
    inc_total: 0,
    more_mult: 1,
    override_value: null,
    post_scaling_total: 0,
    stat_key: stat,
  };
}

function genericBreakdown(build: BuildView, stat: string, finalValue: number): StatBreakdown {
  const incTotal = 25 + build.allocated_nodes.length * 5;
  const moreMult = 1.2;
  const baseTotal = Math.round((finalValue / ((1 + incTotal / 100) * moreMult)) * 100) / 100;
  const entries: BreakdownEntry[] = [
    {
      mod_name: stat,
      mod_type: "BASE",
      primary: true,
      source: firstItemSource(build),
      value: baseTotal,
    },
    {
      mod_name: stat,
      mod_type: "INC",
      primary: true,
      source: "Tree:Notable",
      value: incTotal,
    },
    {
      mod_name: stat,
      mod_type: "MORE",
      primary: true,
      source: "Config:Custom",
      value: 20,
    },
  ];
  return {
    base_total: baseTotal,
    entries,
    final_value: finalValue,
    inc_total: incTotal,
    more_mult: moreMult,
    override_value: null,
    post_scaling_total: 0,
    stat_key: stat,
  };
}

function perSecond(label: string, value: number | null | undefined): BreakdownComponent {
  return { label, unit: "per_second", value: value ?? 0 };
}

/** Formula components of the composite stats, as the Rust engines report them. */
function formulaComponents(build: BuildView, stat: string): readonly BreakdownComponent[] {
  if (stat === "FullDPS") {
    return build.full_dps_skills.map((row) => ({
      ...perSecond(row.skill_name, row.combined_dps),
      detail: `${row.group_label}: ${row.share_percent.toFixed(1)}%`,
    }));
  }
  if (stat === "CombinedDPS") {
    return [
      perSecond("Hit DPS", build.stats["TotalDPS"]),
      perSecond("Damage over time DPS", build.stats["TotalDotDPS"]),
    ];
  }
  return [];
}

/** Synthesizes a realistic stat breakdown from the active mock build. */
function mockStatBreakdown(build: BuildView, stat: string): StatBreakdown | undefined {
  if (!build.evaluated || !build.supported_breakdown_stats.includes(stat)) {
    return undefined;
  }
  const value = build.stats[stat];
  if (typeof value !== "number") {
    return undefined;
  }
  if (stat === "Life") {
    return lifeBreakdown(build, value);
  }
  if (stat.endsWith("Resist")) {
    return resistBreakdown(build, stat, value);
  }
  return { ...genericBreakdown(build, stat, value), components: formulaComponents(build, stat) };
}

/** Returns a demo stat breakdown when the active build's game data is loaded. */
function demoStatBreakdown(
  build: BuildView | undefined,
  loaded: ReadonlySet<Game>,
  stat: string,
): StatBreakdown | undefined {
  if (build === undefined || !loaded.has(build.game)) {
    return undefined;
  }
  return mockStatBreakdown(build, stat);
}

export { mockStatBreakdown, demoStatBreakdown, supportedBreakdownStatsForGame };
