import { describe, expect, it } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import type { JSX } from "react";
import { ToastProvider } from "../../shared/toasts/ToastProvider";
import { usePowerReportToast } from "./use-power-report-toast";

function Probe({ building }: { readonly building: boolean }): JSX.Element {
  usePowerReportToast(building);
  return <p>tree</p>;
}

function renderProbe(building: boolean): (next: boolean) => void {
  const view = render(
    <ToastProvider>
      <Probe building={building} />
    </ToastProvider>,
  );
  return (next) => {
    view.rerender(
      <ToastProvider>
        <Probe building={next} />
      </ToastProvider>,
    );
  };
}

describe("power report toast", () => {
  it("shows while the power report builds and hides when it is ready", async () => {
    const rerender = renderProbe(true);
    expect(screen.getByRole("status").textContent).toContain("Building Power Report...");
    rerender(false);
    await waitFor(() => {
      expect(screen.queryByRole("status")).toBeNull();
    });
  });

  it("shows nothing while no report builds", () => {
    renderProbe(false);
    expect(screen.queryByRole("status")).toBeNull();
  });
});
