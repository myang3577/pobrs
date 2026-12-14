// A short ternary picks the label of the end of the slider.
/* oxlint-disable eslint/no-ternary */

// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { MAX_MINIMUM, MAX_WEIGHT } from "../saved/search-rows";
import { FinderRow } from "../options/FinderRow";
import type { JSX } from "react";
import type { NodeWeightControls } from "./use-node-weights";
import type { NodeWeights } from "../saved/search-rows";

const MIN_VALUE = 0;
const WEIGHT_STEP = 0.001;
const MINIMUM_STEP = 1;
const WEIGHT_DIGITS = 3;

/** The range, the step, and the label of the value of each slider, as upstream labels it. */
function sliderScale(
  field: keyof NodeWeights,
  value: number,
): { readonly max: number; readonly step: number; readonly text: string } {
  if (field !== "minimum") {
    return { max: MAX_WEIGHT, step: WEIGHT_STEP, text: value.toFixed(WEIGHT_DIGITS) };
  }
  const text = value >= MAX_MINIMUM ? "Required" : String(Math.round(value));
  return { max: MAX_MINIMUM, step: MINIMUM_STEP, text };
}

interface WeightSliderProps {
  readonly label: string;
  readonly title: string;
  readonly field: keyof NodeWeights;
  readonly controls: NodeWeightControls;
  readonly disabled?: boolean | undefined;
}

/** A weight slider with its value right of it. */
function WeightSlider({ controls, disabled, field, label, title }: WeightSliderProps): JSX.Element {
  const value = controls.weights[field];
  const scale = sliderScale(field, value);
  return (
    <FinderRow label={label} title={title}>
      {(id) => (
        <>
          <input
            id={id}
            type="range"
            min={MIN_VALUE}
            max={scale.max}
            step={scale.step}
            value={value}
            disabled={disabled}
            onChange={(event) => {
              controls.handleWeights({ [field]: Number(event.currentTarget.value) });
            }}
          />
          <span>{scale.text}</span>
        </>
      )}
    </FinderRow>
  );
}

export { WeightSlider };
