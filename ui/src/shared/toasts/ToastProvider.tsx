// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX, ReactNode } from "react";
import { ToastCard } from "./ToastCard";
import { ToastContext } from "./toast-context";
import { useMemo } from "react";
import { useToastList } from "./use-toast-list";

/**
 * Holds the toasts of the app shell and shows them at the bottom left, the oldest at the bottom,
 * as upstream `ToastNotification` does.
 */
function ToastProvider({ children }: { readonly children: ReactNode }): JSX.Element {
  const { add, remove, toasts } = useToastList();
  const value = useMemo(() => ({ add, remove }), [add, remove]);
  return (
    <ToastContext value={value}>
      {children}
      <section className="toast-stack" aria-label="Notifications">
        {toasts.map((toast) => (
          <ToastCard
            key={toast.id}
            toast={toast}
            onDismiss={() => {
              remove(toast.id);
            }}
          />
        ))}
      </section>
    </ToastContext>
  );
}

export { ToastProvider };
