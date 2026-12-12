import { createContext, useContext } from "react";

/** The toasts of the app shell, like upstream `ToastNotification`. */
interface Toasts {
  /** Shows a toast. The first line of `message` is its title. Returns the ID of the toast. */
  readonly add: (message: string) => number;
  /** Hides the toast. An ID that is not shown does nothing. */
  readonly remove: (id: number) => void;
}

const NO_TOAST_ID = 0;

const NO_TOASTS: Toasts = {
  add: () => NO_TOAST_ID,
  remove: () => {
    // Without a provider, no toast shows.
  },
};

const ToastContext = createContext<Toasts>(NO_TOASTS);

/** The toasts of the app shell. */
function useToasts(): Toasts {
  return useContext(ToastContext);
}

export { ToastContext, useToasts };
export type { Toasts };
