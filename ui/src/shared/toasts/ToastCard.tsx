import type { JSX } from "react";

interface Toast {
  readonly id: number;
  readonly message: string;
  readonly hiding: boolean;
}

/** The first line of a message is the title. The other lines are the body. */
function splitMessage(message: string): { readonly title: string; readonly body: string } {
  const [title = "", ...body] = message.split("\n");
  return { body: body.join("\n"), title };
}

function toastClass(hiding: boolean): string {
  if (hiding) {
    return "toast hiding";
  }
  return "toast";
}

/** One toast: a title line, the body lines, and a Dismiss button. */
function ToastCard({
  toast,
  onDismiss,
}: {
  readonly toast: Toast;
  readonly onDismiss: () => void;
}): JSX.Element {
  const { body, title } = splitMessage(toast.message);
  return (
    <div role="status" aria-label={title} className={toastClass(toast.hiding)}>
      <strong className="toast-title">{title}</strong>
      {body !== "" && <p className="toast-body">{body}</p>}
      <button type="button" onClick={onDismiss}>
        Dismiss
      </button>
    </div>
  );
}

export { ToastCard };
export type { Toast };
