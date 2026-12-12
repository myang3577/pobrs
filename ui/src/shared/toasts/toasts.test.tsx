import {
  act,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { JSX } from "react";
import { ToastProvider } from "./ToastProvider";
import type { Toasts } from "./toast-context";
import { useToasts } from "./toast-context";

function Probe(): JSX.Element {
  const { add } = useToasts();
  return <p>{add("Lost")}</p>;
}

function renderToasts(): { readonly current: Toasts } {
  return renderHook(useToasts, { wrapper: ToastProvider }).result;
}

describe("toasts of the app shell", () => {
  it("shows the first line as the title and the other lines as the body", () => {
    const toasts = renderToasts();
    act(() => {
      toasts.current.add("Update Available\nAn update has been downloaded");
    });
    const toast = screen.getByRole("status");
    expect(toast.querySelector(".toast-title")?.textContent).toBe("Update Available");
    expect(toast.querySelector(".toast-body")?.textContent).toBe("An update has been downloaded");
  });

  it("stacks toasts and hides one with its Dismiss button", async () => {
    const toasts = renderToasts();
    act(() => {
      toasts.current.add("First");
      toasts.current.add("Second");
    });
    expect(screen.getAllByRole("status").map((toast) => toast.textContent)).toStrictEqual([
      "FirstDismiss",
      "SecondDismiss",
    ]);
    fireEvent.click(
      within(screen.getByRole("status", { name: "First" })).getByRole("button", {
        name: "Dismiss",
      }),
    );
    await waitFor(() => {
      expect(screen.getAllByRole("status").map((toast) => toast.textContent)).toStrictEqual([
        "SecondDismiss",
      ]);
    });
  });

  it("removes a toast by its ID, and ignores an ID that is not shown", async () => {
    const toasts = renderToasts();
    let id = 0;
    act(() => {
      id = toasts.current.add("Building Power Report...");
    });
    act(() => {
      toasts.current.remove(id);
      toasts.current.remove(id);
    });
    await waitFor(() => {
      expect(screen.queryByRole("status")).toBeNull();
    });
  });

  it("does nothing without a provider", () => {
    render(<Probe />);
    expect(screen.queryByRole("status")).toBeNull();
  });
});
