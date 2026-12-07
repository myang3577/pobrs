// Fallback copy uses execCommand when the async Clipboard API is unavailable or rejected.
/* oxlint-disable typescript/no-deprecated */

function createHiddenTextarea(text: string): HTMLTextAreaElement {
  const textarea = document.createElement("textarea");
  textarea.value = text;
  textarea.setAttribute("readonly", "");
  textarea.style.position = "fixed";
  textarea.style.opacity = "0";
  document.body.append(textarea);
  textarea.select();
  return textarea;
}

function activeHtmlElement(): HTMLElement | undefined {
  if (document.activeElement instanceof HTMLElement) {
    return document.activeElement;
  }
  return undefined;
}

function legacyCopy(text: string): boolean {
  if (typeof document.execCommand !== "function") {
    return false;
  }
  const previousFocus = activeHtmlElement();
  const textarea = createHiddenTextarea(text);
  try {
    return document.execCommand("copy");
  } finally {
    textarea.remove();
    if (previousFocus !== undefined && previousFocus.isConnected) {
      previousFocus.focus();
    }
  }
}

/**
 * Writes `text` to the system clipboard, falling back to `document.execCommand("copy")` when
 * the async Clipboard API is unavailable or rejects at runtime (for example in WKWebView).
 */
async function writeClipboardText(text: string): Promise<boolean> {
  if (typeof navigator.clipboard?.writeText === "function") {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // Fall back to execCommand when Clipboard API rejects at runtime (e.g. WKWebView).
    }
  }
  return legacyCopy(text);
}

export { writeClipboardText };
