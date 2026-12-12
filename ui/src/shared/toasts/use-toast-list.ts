import { useCallback, useEffect, useRef, useState } from "react";
import type { Toast } from "./ToastCard";

/** Upstream `HIDE_DURATION`, in milliseconds. The show animation is in the style sheet. */
const HIDE_MS = 75;
const FIRST_ID = 1;

function markHiding(list: readonly Toast[], id: number): readonly Toast[] {
  return list.map((toast) => {
    if (toast.id === id) {
      return { ...toast, hiding: true };
    }
    return toast;
  });
}

/** The toast list, the function that adds one, and the one that hides one and then removes it. */
function useToastList(): {
  readonly toasts: readonly Toast[];
  readonly add: (message: string) => number;
  readonly remove: (id: number) => void;
} {
  const [toasts, setToasts] = useState<readonly Toast[]>([]);
  const nextId = useRef(FIRST_ID);
  const timers = useRef(new Set<ReturnType<typeof setTimeout>>());
  useEffect(() => {
    const pending = timers.current;
    return (): void => {
      for (const timer of pending) {
        clearTimeout(timer);
      }
    };
  }, []);
  const add = useCallback((message: string): number => {
    const id = nextId.current;
    nextId.current += 1;
    setToasts((list) => [...list, { hiding: false, id, message }]);
    return id;
  }, []);
  const remove = useCallback((id: number): void => {
    setToasts((list) => markHiding(list, id));
    const timer = setTimeout(() => {
      timers.current.delete(timer);
      setToasts((list) => list.filter((toast) => toast.id !== id));
    }, HIDE_MS);
    timers.current.add(timer);
  }, []);
  return { add, remove, toasts };
}

export { useToastList };
