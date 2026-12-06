// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { GemNumberField } from "../GemNumberField";
import type { GemNumberFieldProps } from "../GemNumberField";
import type { JSX } from "react";
import { useState } from "react";

type RankOverrideFieldProps = Omit<GemNumberFieldProps, "onChange" | "onCommit" | "placeholder"> & {
  /** Hint text of an empty box: the value that the ranking uses without an override. */
  readonly placeholder: string;
  /** Receives the typed text on blur or Enter, when it differs from `value`. */
  readonly onCommit: (value: string) => void;
};

/**
 * A level or quality override that keeps the typed text as a draft. Each commit starts a new
 * ranking, so typing `20` requests one ranking instead of one per digit.
 */
function RankOverrideField({
  caption,
  label,
  min,
  max,
  placeholder,
  value,
  onCommit,
}: RankOverrideFieldProps): JSX.Element {
  const [draft, setDraft] = useState(value);
  return (
    <GemNumberField
      caption={caption}
      label={label}
      min={min}
      max={max}
      placeholder={placeholder}
      value={draft}
      onChange={setDraft}
      onCommit={() => {
        if (draft !== value) {
          onCommit(draft);
        }
      }}
    />
  );
}

export { RankOverrideField };
