import { useCallback, useState } from "react";

/** Whether the pointer or the focus is on a control, for its tooltip. */
interface Hover {
  readonly open: boolean;
  readonly handleShow: () => void;
  readonly handleHide: () => void;
}

/** The hover state of a control with a tooltip that mounts only while it shows. */
function useHover(): Hover {
  const [open, setOpen] = useState(false);
  const handleShow = useCallback(() => {
    setOpen(true);
  }, []);
  const handleHide = useCallback(() => {
    setOpen(false);
  }, []);
  return { handleHide, handleShow, open };
}

export { useHover };
