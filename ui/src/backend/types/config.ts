/** A value that a config option can have. */
type ConfigScalar = boolean | number | string;

type ConfigOptionKind = "check" | "count" | "countAllowZero" | "float" | "integer" | "list";

interface ConfigChoice {
  readonly label: string;
  readonly value: ConfigScalar;
  readonly tooltip: string | null;
}

/** A config option of upstream. */
interface ConfigOption {
  readonly id: string;
  /** Name of the config input. Options can share a name. */
  readonly name: string;
  readonly label: string;
  /** Heading above the option, for example the name of its skill. */
  readonly heading: string | null;
  readonly kind: ConfigOptionKind;
  /** The value without an input. `null` for a list that applies none of its choices. */
  readonly default: ConfigScalar | null;
  /** Number that an empty field stands for. */
  readonly placeholder: number | null;
  readonly choices: readonly ConfigChoice[];
  readonly tooltip: string | null;
  /** Whether the option stays hidden when the build does not use it, also with "Show all". */
  readonly hide_if_invalid: boolean;
}

/** A section of the Config tab, in the order of upstream. */
interface ConfigSection {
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

/** A config value sent to `set_config_input`. */
type ConfigValue =
  | { readonly type: "bool"; readonly value: boolean }
  | { readonly type: "number"; readonly value: number }
  | { readonly type: "text"; readonly value: string };

export type {
  ConfigChoice,
  ConfigKind,
  ConfigOption,
  ConfigOptionKind,
  ConfigScalar,
  ConfigSection,
  ConfigValue,
  ConfigView,
  CustomModBlockView,
};
