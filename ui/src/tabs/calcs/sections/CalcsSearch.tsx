// Inline handlers and DOM events are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useRef, useState } from "react";
import type { JSX } from "react";

interface CalcsSearchProps {
  readonly value: string;
  readonly onChange: (value: string) => void;
}

const EMPTY_LENGTH = 0;

/**
 * Top-left 260×20 Search edit of the Calcs tab (`CalcsTab.lua:41,319-331`, `EditControl:77-81`).
 * Focuses on Ctrl+F (or Cmd+F) and shows an `x` clear button when hovered and non-empty.
 */
function CalcsSearch({ value, onChange }: CalcsSearchProps): JSX.Element {
  const inputRef = useRef<HTMLInputElement>(null);
  const [hovered, setHovered] = useState(false);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent): void {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
        event.preventDefault();
        inputRef.current?.focus();
        inputRef.current?.select();
      }
    }
    globalThis.addEventListener("keydown", handleKeyDown);
    return (): void => {
      globalThis.removeEventListener("keydown", handleKeyDown);
    };
  }, []);

  return (
    <div
      className="calcs-search"
      onMouseEnter={() => {
        setHovered(true);
      }}
      onMouseLeave={() => {
        setHovered(false);
      }}
    >
      <input
        ref={inputRef}
        type="text"
        className="calcs-search-input"
        aria-label="Search"
        placeholder="Search"
        maxLength={100}
        value={value}
        onChange={(event) => {
          onChange(event.target.value);
        }}
      />
      {hovered && value.length > EMPTY_LENGTH && (
        <button
          type="button"
          className="calcs-search-clear"
          aria-label="Clear search"
          onClick={() => {
            onChange("");
            inputRef.current?.focus();
          }}
        >
          x
        </button>
      )}
    </div>
  );
}

export { CalcsSearch };
