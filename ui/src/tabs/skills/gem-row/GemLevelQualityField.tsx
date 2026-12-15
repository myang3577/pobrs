import { ConfigNumberInput } from "../../config/ConfigNumberInput";
import type { JSX } from "react";

interface GemLevelQualityFieldProps {
  readonly name: string;
  readonly value: number;
  /** The source of a granted gem sets the value, so the field is disabled. */
  readonly fixed: boolean;
  readonly min: number;
  readonly max: number;
  readonly onCommit: (value: number) => Promise<boolean>;
}

/** The level or the quality of a gem. */
function GemLevelQualityField({
  name,
  value,
  fixed,
  min,
  max,
  onCommit,
}: GemLevelQualityFieldProps): JSX.Element {
  if (fixed) {
    return (
      <input
        type="number"
        aria-label={name}
        className="gem-number"
        value={value}
        disabled
        readOnly
      />
    );
  }
  return (
    <ConfigNumberInput
      key={`${name}:${value}`}
      name={name}
      className="gem-number"
      value={String(value)}
      min={min}
      max={max}
      integer
      onCommit={onCommit}
    />
  );
}

export { GemLevelQualityField };
