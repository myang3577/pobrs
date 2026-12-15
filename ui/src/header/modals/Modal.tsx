// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, ReactNode } from "react";
import { useEffect, useRef } from "react";

interface ModalProps {
  readonly title: string;
  readonly children: ReactNode;
  readonly className?: string | undefined;
  readonly onClose: () => void;
  readonly closeButton?: boolean | undefined;
}

const FOCUSABLE_SELECTOR = [
  'button:not(:disabled):not([tabindex="-1"])',
  'a[href]:not([tabindex="-1"])',
  'input:not(:disabled):not([type="hidden"]):not([tabindex="-1"])',
  'select:not(:disabled):not([tabindex="-1"])',
  'summary:not([tabindex="-1"])',
  'textarea:not(:disabled):not([tabindex="-1"])',
  '[tabindex]:not([tabindex="-1"])',
].join(", ");

function isFirstDirectSummary(details: HTMLElement, child: HTMLElement): boolean {
  if (child.tagName !== "SUMMARY") {
    return false;
  }
  for (const node of details.children) {
    if (node.tagName === "SUMMARY") {
      return node === child;
    }
  }
  return false;
}

function isInsideClosedDetails(element: HTMLElement): boolean {
  let child: HTMLElement = element;
  let ancestor = element.parentElement;
  while (ancestor !== null) {
    if (
      ancestor.tagName === "DETAILS" &&
      !ancestor.hasAttribute("open") &&
      !isFirstDirectSummary(ancestor, child)
    ) {
      return true;
    }
    child = ancestor;
    ancestor = ancestor.parentElement;
  }
  return false;
}

function focusablesIn(container: HTMLElement): readonly HTMLElement[] {
  return [...container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)].filter(
    (element) =>
      element.tabIndex >= 0 &&
      element.closest("[hidden]") === null &&
      !isInsideClosedDetails(element),
  );
}

function focusEdge(event: KeyboardEvent, target: HTMLElement | undefined): void {
  event.preventDefault();
  target?.focus();
}

function wrapTabBoundary(
  event: KeyboardEvent,
  dialog: HTMLElement,
  items: readonly HTMLElement[],
): void {
  const [first] = items;
  const last = items.at(-1);
  const active = document.activeElement;
  const inside = active instanceof Node && dialog.contains(active);
  if (event.shiftKey && (!inside || active === first || active === dialog)) {
    focusEdge(event, last);
  } else if (!event.shiftKey && (!inside || active === last)) {
    focusEdge(event, first);
  }
}

function trapTab(event: KeyboardEvent, dialog: HTMLElement): void {
  const items = focusablesIn(dialog);
  if (items.length === 0) {
    event.preventDefault();
    dialog.focus();
    return;
  }
  wrapTabBoundary(event, dialog, items);
}

function focusInitialTarget(dialog: HTMLElement | null): void {
  if (dialog === null) {
    return;
  }
  const active = document.activeElement;
  if (active instanceof Node && dialog.contains(active)) {
    return;
  }
  const [first] = focusablesIn(dialog);
  (first ?? dialog).focus();
}

function activeHtmlElement(): HTMLElement | undefined {
  if (document.activeElement instanceof HTMLElement) {
    return document.activeElement;
  }
  return undefined;
}

/** Dialog with a title and a Close button. Traps Tab focus and restores focus on close. */
function Modal({
  title,
  children,
  className,
  onClose,
  closeButton = true,
}: ModalProps): JSX.Element {
  const dialogRef = useRef<HTMLDivElement>(null);
  const onCloseRef = useRef(onClose);

  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);

  useEffect(() => {
    const previousFocus = activeHtmlElement();
    focusInitialTarget(dialogRef.current);
    function onKeyDown(event: KeyboardEvent): void {
      if (event.key === "Escape") {
        onCloseRef.current();
        return;
      }
      if (event.key === "Tab" && dialogRef.current !== null) {
        trapTab(event, dialogRef.current);
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
      if (previousFocus !== undefined && previousFocus.isConnected) {
        previousFocus.focus();
      }
    };
  }, []);

  const modalClass = ["modal", className].filter(Boolean).join(" ");
  return (
    <div className="modal-backdrop">
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        tabIndex={-1}
        className={modalClass}
      >
        <div className="modal-head">
          <h2>{title}</h2>
          {closeButton && (
            <button type="button" onClick={onClose}>
              Close
            </button>
          )}
        </div>
        {children}
      </div>
    </div>
  );
}

export { Modal };
