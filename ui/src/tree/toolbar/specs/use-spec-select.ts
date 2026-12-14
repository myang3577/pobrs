import { useCallback, useEffect, useRef, useState } from "react";
import type { NamedSetSummary } from "../../../backend/types";

interface SpecSelection {
  readonly sets: readonly NamedSetSummary[];
  readonly active: number;
  readonly onSelect: (id: number) => Promise<boolean>;
  readonly onManageSpecs: (() => void) | undefined;
}

interface KeyEvent {
  readonly key: string;
  readonly preventDefault: () => void;
  readonly stopPropagation: () => void;
}

interface FocusEvent {
  readonly currentTarget: { readonly contains: (target: Element) => boolean };
  readonly relatedTarget: EventTarget | null;
}

interface ClickEvent {
  readonly currentTarget: { readonly focus: () => void };
}

interface SelectState {
  readonly activeIndex: number;
  readonly bindAnchor: (element: Element | null) => void;
  readonly open: boolean;
  readonly pointed: number;
  readonly tooltipSpec: number | undefined;
  readonly handleKey: (event: KeyEvent) => void;
  readonly handleClick: (event: ClickEvent) => void;
  readonly handleBlur: (event: FocusEvent) => void;
  readonly handleLeave: () => void;
  readonly handleHoverCurrent: () => void;
  readonly handleHoverOption: (event: { readonly target: EventTarget }) => void;
  readonly handlePickOption: (event: { readonly target: EventTarget }) => void;
}

const FIRST_INDEX = 0;
const PREVIOUS = -1;
const NEXT = 1;

function optionIndex(target: EventTarget): number | undefined {
  if (target instanceof Element) {
    const index = target.closest<HTMLElement>("[data-spec-index]")?.dataset["specIndex"];
    if (index !== undefined) {
      return Number(index);
    }
  }
  return undefined;
}

function tooltipId(
  selection: SpecSelection,
  open: boolean,
  { pointed, closedHover }: { readonly pointed: number; readonly closedHover: boolean },
): number | undefined {
  if (open) {
    return selection.sets[pointed]?.id;
  }
  if (closedHover) {
    return selection.active;
  }
  return undefined;
}

interface KeyActions {
  readonly open: boolean;
  readonly step: (direction: number) => void;
  readonly toggle: () => void;
  readonly close: () => void;
}

const STEP_BY_KEY: Readonly<Record<string, number | undefined>> = {
  ArrowDown: NEXT,
  ArrowUp: PREVIOUS,
};

function handleDropdownKey(event: KeyEvent, actions: KeyActions): void {
  const step = STEP_BY_KEY[event.key];
  if (typeof step === "number") {
    event.preventDefault();
    actions.step(step);
  } else if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    actions.toggle();
  } else if (event.key === "Escape" && actions.open) {
    event.preventDefault();
    event.stopPropagation();
    actions.close();
  }
}

function useDropdownKeys(
  options: {
    readonly open: boolean;
    readonly pointed: number;
    readonly lastIndex: number;
    readonly activeIndex: number;
  },
  actions: {
    readonly setOpen: (open: boolean) => void;
    readonly setHoveredIndex: (index: number | undefined) => void;
    readonly choose: (index: number) => void;
    readonly close: () => void;
  },
): SelectState["handleKey"] {
  return useCallback(
    (event: KeyEvent) => {
      const { open, pointed, lastIndex, activeIndex } = options;
      handleDropdownKey(event, {
        close: actions.close,
        open,
        step: (step) => {
          let index = activeIndex;
          if (open) {
            index = Math.min(lastIndex, Math.max(FIRST_INDEX, pointed + step));
          }
          actions.setHoveredIndex(index);
          actions.setOpen(true);
        },
        toggle: () => {
          if (open) {
            actions.choose(pointed);
          } else {
            actions.setOpen(true);
          }
        },
      });
    },
    [actions, options],
  );
}

function useSelectActions(
  options: SpecSelection,
  hover: {
    readonly open: boolean;
    readonly setOpen: (open: boolean) => void;
    readonly setHoveredIndex: (index: number | undefined) => void;
    readonly setClosedHover: (hovered: boolean) => void;
  },
): Pick<
  SelectState,
  | "handleClick"
  | "handleBlur"
  | "handleLeave"
  | "handleHoverCurrent"
  | "handleHoverOption"
  | "handlePickOption"
> & {
  readonly choose: (index: number) => void;
  readonly close: () => void;
} {
  const { open, setOpen, setHoveredIndex, setClosedHover } = hover;
  const close = useCallback(() => {
    setOpen(false);
    setHoveredIndex(undefined);
  }, [setHoveredIndex, setOpen]);
  const choose = useCallback(
    (index: number) => {
      close();
      const set = options.sets[index];
      if (set === undefined) {
        options.onManageSpecs?.();
      } else if (set.id !== options.active) {
        void options.onSelect(set.id);
      }
    },
    [close, options],
  );
  const handleClick = useCallback(
    (event: ClickEvent) => {
      if (open) {
        close();
      } else {
        // WebKit does not move focus to a clicked button, so keyboard keys would miss the menu.
        event.currentTarget.focus();
        setOpen(true);
      }
    },
    [close, open, setOpen],
  );
  const handleBlur = useCallback(
    (event: FocusEvent) => {
      if (
        !(event.relatedTarget instanceof Element) ||
        !event.currentTarget.contains(event.relatedTarget)
      ) {
        close();
      }
    },
    [close],
  );
  const handleLeave = useCallback(() => {
    setClosedHover(false);
    setHoveredIndex(undefined);
  }, [setClosedHover, setHoveredIndex]);
  const handleHoverCurrent = useCallback(() => {
    setClosedHover(true);
  }, [setClosedHover]);
  const handleHoverOption = useCallback(
    ({ target }: { readonly target: EventTarget }) => {
      setHoveredIndex(optionIndex(target));
    },
    [setHoveredIndex],
  );
  const handlePickOption = useCallback(
    ({ target }: { readonly target: EventTarget }) => {
      const index = optionIndex(target);
      if (index !== undefined) {
        choose(index);
      }
    },
    [choose],
  );
  return {
    choose,
    close,
    handleBlur,
    handleClick,
    handleHoverCurrent,
    handleHoverOption,
    handleLeave,
    handlePickOption,
  };
}

function lastOptionIndex(selection: SpecSelection): number {
  if (selection.onManageSpecs === undefined) {
    return selection.sets.length - NEXT;
  }
  return selection.sets.length;
}

function useOutsideClose(open: boolean, close: () => void): (element: Element | null) => void {
  const anchor = useRef<Element>(undefined);
  const bindAnchor = useCallback((element: Element | null) => {
    anchor.current = element ?? undefined;
  }, []);
  useEffect(() => {
    function onMouseDown(event: { readonly target: EventTarget | null }): void {
      if (event.target instanceof Node && anchor.current?.contains(event.target) === false) {
        close();
      }
    }
    if (open) {
      document.addEventListener("mousedown", onMouseDown);
    }
    return (): void => {
      document.removeEventListener("mousedown", onMouseDown);
    };
  }, [close, open]);
  return bindAnchor;
}

function useSpecSelect(selection: SpecSelection): SelectState {
  const [open, setOpen] = useState(false);
  const [hoveredIndex, setHoveredIndex] = useState<number>();
  const [closedHover, setClosedHover] = useState(false);
  const activeIndex = Math.max(
    FIRST_INDEX,
    selection.sets.findIndex((set) => set.id === selection.active),
  );
  const pointed = hoveredIndex ?? activeIndex;
  const actions = useSelectActions(selection, { open, setClosedHover, setHoveredIndex, setOpen });
  const bindAnchor = useOutsideClose(open, actions.close);
  const handleKey = useDropdownKeys(
    { activeIndex, lastIndex: lastOptionIndex(selection), open, pointed },
    { ...actions, setHoveredIndex, setOpen },
  );
  return {
    ...actions,
    activeIndex,
    bindAnchor,
    handleKey,
    open,
    pointed,
    tooltipSpec: tooltipId(selection, open, { closedHover, pointed }),
  };
}

export { useSpecSelect };
export type { SpecSelection };
