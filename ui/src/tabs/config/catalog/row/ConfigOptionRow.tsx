// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, IpcClient } from "../../../../backend/types";
import type { ConfigChoice, ConfigOption, ConfigScalar } from "../../../../backend/types/config";
import type { OptionRow, OptionValue } from "../options";
import type { JSX } from "react";
import { OptionControl } from "../OptionControl";
import type { PreviewTarget } from "./use-option-preview";
import { StatDiffSection } from "../../../../shared/StatDiffSection";
import type { VisibleOption } from "../visible-sections";
import { tooltipLines } from "./option-tooltip";
import { useOptionPreview } from "./use-option-preview";
import { useRowHover } from "./use-row-hover";
import { useState } from "react";

const NONE = 0;
const DAMAGE_TYPE = "enemyDamageType";

/** The value that the control shows, and whether a boss skill preset locks it. */
interface ShownValue {
  readonly value: OptionValue;
  readonly locked: boolean;
}

interface ConfigOptionRowProps {
  readonly row: VisibleOption;
  readonly build: BuildView;
  readonly preview: IpcClient["previewConfigValue"];
  /** The selected boss skill preset, which sets the enemy damage type. */
  readonly bossPreset: ConfigChoice | undefined;
  readonly onChange: (row: OptionRow, value: ConfigScalar) => Promise<boolean>;
  readonly onClear: (row: OptionRow) => Promise<boolean>;
}

function shownValue({ option, value }: VisibleOption, bossPreset?: ConfigChoice): ShownValue {
  if (option.name !== DAMAGE_TYPE || bossPreset === undefined) {
    return { locked: false, value };
  }
  return { locked: true, value: { ...value, shown: bossPreset.boss_damage_type ?? value.shown } };
}

/**
 * The value to preview: the other state of a checkbox, or the pointed entry of an open list when it
 * is not the selected one, while the pointer is over the row. Upstream previews no invalid option.
 */
function previewTarget(
  { option, invalid }: VisibleOption,
  hovered: boolean,
  { shown, pointed }: { readonly shown: string; readonly pointed: ConfigChoice | undefined },
): PreviewTarget | undefined {
  if (!hovered || invalid) {
    return undefined;
  }
  if (option.kind === "check") {
    return { id: option.id, value: shown !== "true" };
  }
  if (pointed !== undefined && String(pointed.value) !== shown) {
    return { id: option.id, value: pointed.value };
  }
  return undefined;
}

function diffHeading(option: ConfigOption): string {
  if (option.kind === "check") {
    return "Toggling this option will give you";
  }
  return "Selecting this option will give you";
}

/**
 * An option of a section. A hover shows the tooltip of upstream: the help text, the sources that
 * already grant the conditions of a checkbox, the invalid warning, and the stat change of a click
 * on a checkbox or on the pointed entry of a list.
 */
function ConfigOptionRow(props: ConfigOptionRowProps): JSX.Element {
  const { row, build, onChange, onClear } = props;
  const { hovered, handleHover, handleHoverEnd } = useRowHover();
  const [pointed, setPointed] = useState<ConfigChoice>();
  const shown = shownValue(row, props.bossPreset);
  const choice =
    pointed ?? row.option.choices.find(({ value }) => String(value) === shown.value.shown);
  const deltas = useOptionPreview({
    build,
    load: props.preview,
    target: previewTarget(row, hovered, { pointed, shown: shown.value.shown }),
  });
  const lines = tooltipLines(row, build, choice);
  return (
    <div
      className="config-option"
      data-changed={row.value.changed}
      data-invalid={row.invalid}
      data-active-source={row.option.id in build.config_condition_sources}
      onMouseEnter={handleHover}
      onMouseLeave={handleHoverEnd}
      onFocus={handleHover}
      onBlur={handleHoverEnd}
    >
      <OptionControl
        option={row.option}
        value={shown.value}
        disabled={shown.locked}
        onPointChoice={setPointed}
        onChange={async (next) => onChange(row, next)}
        onClear={async () => onClear(row)}
      />
      {hovered && (lines.length > NONE || (deltas?.length ?? NONE) > NONE) && (
        <div
          className="config-option-tooltip"
          role="tooltip"
          data-list-open={pointed !== undefined}
        >
          {lines.map(({ text, tone }) => (
            <div key={text} data-tone={tone}>
              {text}
            </div>
          ))}
          {deltas !== undefined && (
            <StatDiffSection
              heading={diffHeading(row.option)}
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
