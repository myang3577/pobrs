import type { BuildView } from "./index";

/** A value that a config option can have. */
type ConfigScalar = boolean | number | string;

type ConfigOptionKind = "check" | "count" | "countAllowZero" | "float" | "integer" | "list";

interface ConfigChoice {
  readonly label: string;
  readonly value: ConfigScalar;
  readonly tooltip: string | null;
  /** The enemy damage type that this boss skill preset sets. */
  readonly boss_damage_type: string | null;
}

/** A config option of upstream. */
interface ConfigOption {
  readonly id: string;
  /** Name of the config input. Options can share a name. */
  readonly name: string;
  readonly label: string;
  readonly kind: ConfigOptionKind;
  /** The value without an input. `null` for a list that applies none of its choices. */
  readonly default: ConfigScalar | null;
  /** Number that an empty field stands for. */
  readonly placeholder: number | null;
  readonly choices: readonly ConfigChoice[];
  readonly tooltip: string | null;
  /** Whether the option stays hidden while the build does not use it, also with a saved value. */
  readonly hide_if_invalid: boolean;
  /** Whether "Show All Configurations" leaves the option hidden while the build does not use it. */
  readonly show_all_excluded: boolean;
  /** The same for the Compare tab. */
  readonly compare_show_all_excluded: boolean;
}

/** A label-only row of a section, such as the name of a skill above its options. */
interface ConfigHeading {
  readonly id: string;
  readonly label: string;
  /** Number of options of the section above the heading. */
  readonly before: number;
  readonly show_all_excluded: boolean;
}

/** A section of the Configuration tab, in the order of upstream. */
interface ConfigSection {
  /** Preferred column, numbered from one. */
  readonly column: number | null;
  readonly headings: readonly ConfigHeading[];
  readonly name: string;
  readonly options: readonly ConfigOption[];
}

type ConfigKind = "bool" | "number" | "text";

interface ConfigView {
  readonly name: string;
  readonly kind: ConfigKind;
  readonly value: string;
}

/** A custom modifier block of the active config set. */
interface CustomModBlockView {
  readonly title: string;
  readonly enabled: boolean;
  readonly text: string;
}

/** One supported modifier line shown in the Mod Browser, with its source categories. */
interface ModBrowserEntry {
  readonly text: string;
  readonly sources: readonly string[];
}

/** A config value sent to `set_config_input`. */
type ConfigValue =
  | { readonly type: "bool"; readonly value: boolean }
  | { readonly type: "number"; readonly value: number }
  | { readonly type: "text"; readonly value: string };

// The Party tab: the buffs of the other members of a party (upstream `PartyTab.lua`).

/** A text box of the Party tab. */
interface PartyBoxView {
  /** Name of the box in the build file, such as `Warcry Skills`. Edits name the box with it. */
  readonly name: string;
  readonly label: string;
  readonly text: string;
  /** Lines of the short view, which the tab shows without "Show Advanced Info". */
  readonly summary: readonly string[];
}

/** The Party tab of a build. */
interface PartyView {
  /** Boxes in the order of upstream. */
  readonly boxes: readonly PartyBoxView[];
  /** Destination of an import and of "Clear". */
  readonly destination: string;
  readonly destinations: readonly string[];
  /** Whether an import appends to the boxes. */
  readonly append: boolean;
  /** Whether the tab shows the text of the boxes. */
  readonly show_advanced_tools: boolean;
  /** Whether the effects of the boxes apply. */
  readonly effects_enabled: boolean;
}

/** An edit of the Party tab. */
type PartyEdit =
  | { readonly type: "text"; readonly name: string; readonly text: string }
  | { readonly type: "destination"; readonly destination: string }
  | { readonly type: "append"; readonly value: boolean }
  | { readonly type: "showAdvancedTools"; readonly value: boolean }
  /** Imports the buffs that a build exports, from its XML or share code. */
  | { readonly type: "import"; readonly input: string }
  /** Empties the boxes of the destination. */
  | { readonly type: "clear" }
  /** Turns the effects off ("Disable Party Effects") or on ("Rebuild All"). */
  | { readonly type: "effects"; readonly enabled: boolean }
  /** Sets whether a save exports the buffs of the build ("Export Support"). */
  | { readonly type: "exportSupport"; readonly value: boolean };

/** The commands of the Party tab. Each one returns the updated build view. */
interface PartyCommands {
  editParty: (edit: PartyEdit) => Promise<BuildView>;
}

export type {
  ConfigChoice,
  ConfigHeading,
  ConfigKind,
  ConfigOption,
  ConfigOptionKind,
  ConfigScalar,
  ConfigSection,
  ConfigValue,
  ConfigView,
  CustomModBlockView,
  ModBrowserEntry,
  PartyBoxView,
  PartyCommands,
  PartyEdit,
  PartyView,
};
