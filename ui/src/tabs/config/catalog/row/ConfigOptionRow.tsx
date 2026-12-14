// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, IpcClient } from "../../../../backend/types";
import type { ConfigChoice, ConfigScalar } from "../../../../backend/types/config";
import type { OptionRow, OptionValue } from "../options";
import type { JSX } from "react";
import { OptionControl } from "../OptionControl";
import { StatDiffSection } from "../../../../shared/StatDiffSection";
import type { VisibleOption } from "../visible-sections";
import { useCheckPreview } from "./use-option-preview";
import { useState } from "react";

const FULL_PERCENT = 100;
const LOW_LIFE_PERCENT = 50;
const NONE = 0;
const DAMAGE_TYPE = "enemyDamageType";
const INVALID = "This config option is conditional with missing source and is invalid.";

interface TooltipLine {
  readonly text: string;
  readonly tone: "danger" | "plain" | "tip";
}

/** The value that the control shows, and whether a boss skill preset locks it. */
interface ShownValue {
  readonly value: OptionValue;
  readonly locked: boolean;
}

interface ConfigOptionRowProps {
  readonly row: VisibleOption;
  readonly build: BuildView;
  readonly preview: IpcClient["previewConfigCheck"];
  /** The selected boss skill preset, which sets the enemy damage type. */
  readonly bossPreset: ConfigChoice | undefined;
  readonly onChange: (row: OptionRow, value: ConfigScalar) => Promise<boolean>;
  readonly onClear: (row: OptionRow) => Promise<boolean>;
}

/** The help text with the life thresholds of the build. */
function helpText(tooltip: string | null, build: BuildView): string | undefined {
  const fullLife = build.stats["FullLifePercentage"] ?? FULL_PERCENT;
  const lowLife = build.stats["LowLifePercentage"] ?? LOW_LIFE_PERCENT;
  return tooltip
    ?.replace("{full_life}", String(fullLife))
    .replace("{low_life_reserved}", String(FULL_PERCENT - lowLife));
}

function shownValue({ option, value }: VisibleOption, bossPreset?: ConfigChoice): ShownValue {
  if (option.name !== DAMAGE_TYPE || bossPreset === undefined) {
    return { locked: false, value };
  }
  return { locked: true, value: { ...value, shown: bossPreset.boss_damage_type ?? value.shown } };
}

function lineIf(shown: boolean, line: TooltipLine): readonly TooltipLine[] {
  if (shown) {
    return [line];
  }
  return [];
}

/** The lines of the tooltip of upstream, without the stat change. */
function tooltipLines(row: VisibleOption, build: BuildView, shown: string): readonly TooltipLine[] {
  const { option, invalid } = row;
  const choice = option.choices.find(({ value }) => String(value) === shown);
  const help = helpText(choice?.tooltip ?? option.tooltip, build) ?? "";
  const sources = build.config_condition_sources[option.id] ?? [];
  return [
    ...lineIf(help !== "", { text: help, tone: "plain" }),
    ...lineIf(sources.length > NONE, {
      text: `Already active from: ${sources.join(", ")}`,
      tone: "tip",
    }),
    ...lineIf(invalid, { text: INVALID, tone: "danger" }),
  ];
}

/** The checkbox to preview. Upstream previews no invalid option. */
function previewId({ option, invalid }: VisibleOption, hovered: boolean): string | undefined {
  if (hovered && option.kind === "check" && !invalid) {
    return option.id;
  }
  return undefined;
}

/**
 * An option of a section. A hover shows the tooltip of upstream: the help text, the sources that
 * already grant the conditions of a checkbox, the invalid warning, and the stat change of a click
 * on a checkbox.
 */
function ConfigOptionRow(props: ConfigOptionRowProps): JSX.Element {
  const { row, build, onChange, onClear } = props;
  const [hovered, setHovered] = useState(false);
  const shown = shownValue(row, props.bossPreset);
  const deltas = useCheckPreview({
    build,
    id: previewId(row, hovered),
    load: props.preview,
    value: shown.value.shown !== "true",
  });
  const lines = tooltipLines(row, build, shown.value.shown);
  return (
    <div
      className="config-option"
      data-changed={row.value.changed}
      data-invalid={row.invalid}
      data-active-source={row.option.id in build.config_condition_sources}
      onMouseEnter={() => {
        setHovered(true);
      }}
      onMouseLeave={() => {
        setHovered(false);
      }}
      onFocus={() => {
        setHovered(true);
      }}
      onBlur={() => {
        setHovered(false);
      }}
    >
      <OptionControl
        option={row.option}
        value={shown.value}
        disabled={shown.locked}
        onChange={async (next) => onChange(row, next)}
        onClear={async () => onClear(row)}
      />
      {hovered && (lines.length > NONE || (deltas?.length ?? NONE) > NONE) && (
        <div className="config-option-tooltip" role="tooltip">
          {lines.map(({ text, tone }) => (
            <div key={text} data-tone={tone}>
              {text}
            </div>
          ))}
          {deltas !== undefined && (
            <StatDiffSection
              heading="Toggling this option will give you"
              deltas={deltas}
              className="config-option-diff"
            />
          )}
        </div>
      )}
    </div>
  );
}

export { ConfigOptionRow };
