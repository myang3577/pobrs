// Inline handlers and DOM events are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// 1-based option indices read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The 1-based row is a small wrapper of the row of values.
/* oxlint-disable react/no-multi-comp */

import type { JSX } from "react";
import { searchMatchAttr } from "../sections/lua-pattern";
import { useMemo } from "react";

/** An entry of a drop-down row. */
interface SelectOption {
  readonly value: string;
  readonly label: string;
}

interface SelectRowProps {
  readonly label: string;
  readonly className: string;
  readonly options: readonly SelectOption[];
  readonly value: string;
  readonly disabled: boolean;
  /** Help of the drop-down. */
  readonly title?: string | undefined;
  readonly search: string;
  readonly onChange: (value: string) => void;
}

interface IndexedSelectRowProps {
  readonly label: string;
  readonly className: string;
  readonly options: readonly string[];
  readonly selected: number;
  readonly disabled: boolean;
  readonly search: string;
  readonly onSelect: (index: number) => void;
}

/** A labelled `<select>` row used inside `View Skill Details`. */
function SelectRow({
  label,
  className,
  options,
  value,
  disabled,
  title,
  search,
  onChange,
}: SelectRowProps): JSX.Element {
  return (
    <tr>
      <th scope="row" data-search-match={searchMatchAttr(label, search)}>
        {label}:
      </th>
      <td>
        <select
          aria-label={label}
          className={className}
          disabled={disabled}
          title={title}
          value={value}
          onChange={(event) => {
            onChange(event.target.value);
          }}
        >
          {options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      </td>
    </tr>
  );
}

/** Shared 1-based `<select>` row used inside `View Skill Details`. */
function IndexedSelectRow({
  label,
  className,
  options,
  selected,
  disabled,
  search,
  onSelect,
}: IndexedSelectRowProps): JSX.Element {
  const entries = useMemo(
    () => options.map((name, offset) => ({ label: name, value: String(offset + 1) })),
    [options],
  );
  return (
    <SelectRow
      label={label}
      className={className}
      options={entries}
      value={String(selected)}
      disabled={disabled}
      search={search}
      onChange={(value) => {
        onSelect(Number(value));
      }}
    />
  );
}

export { IndexedSelectRow, SelectRow };
