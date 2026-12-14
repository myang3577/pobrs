// Inline handlers and DOM events are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// 1-based option indices read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { JSX } from "react";
import { searchMatchAttr } from "../sections/lua-pattern";
import { withKeys } from "../../../shared/with-keys";

interface IndexedSelectRowProps {
  readonly label: string;
  readonly className: string;
  readonly options: readonly string[];
  readonly selected: number;
  readonly disabled: boolean;
  readonly search: string;
  readonly onSelect: (index: number) => void;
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
          value={String(selected)}
          onChange={(event) => {
            onSelect(Number(event.target.value));
          }}
        >
          {withKeys(options, (name) => name).map(({ item, key }, offset) => (
            <option key={key} value={String(offset + 1)}>
              {item}
            </option>
          ))}
        </select>
      </td>
    </tr>
  );
}

export { IndexedSelectRow };
