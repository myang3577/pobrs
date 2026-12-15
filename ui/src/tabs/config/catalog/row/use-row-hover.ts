import { useCallback, useState } from "react";

/** Whether the pointer or the focus is on a row, which shows its tooltip. */
interface RowHover {
  readonly hovered: boolean;
  readonly handleHover: () => void;
  readonly handleHoverEnd: () => void;
}

/** The hover of a config option row. Focus counts as a hover, for the keyboard. */
function useRowHover(): RowHover {
  const [hovered, setHovered] = useState(false);
  const handleHover = useCallback(() => {
    setHovered(true);
  }, []);
  const handleHoverEnd = useCallback(() => {
    setHovered(false);
  }, []);
  return { handleHover, handleHoverEnd, hovered };
}

export { useRowHover };
