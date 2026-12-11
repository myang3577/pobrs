import { useEffect, useState } from "react";

/** `value` after it stays the same for `delayMs`. */
function useDebouncedValue<TValue>(value: TValue, delayMs: number): TValue {
  const [debounced, setDebounced] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => {
      setDebounced(value);
    }, delayMs);
    return (): void => {
      clearTimeout(timer);
    };
  }, [delayMs, value]);
  return debounced;
}

export { useDebouncedValue };
