// Test bodies read as one sequence of user steps.

import { POE1_XML, importBuild, openTab, renderApp } from "../../testing/test-support";
import { describe, expect, it } from "vitest";
import { fireEvent, screen } from "@testing-library/react";

/** The text height of the notes after the zoom events. */
function sizeAfter(...events: readonly (() => void)[]): string {
  for (const event of events) {
    event();
  }
  return screen.getByLabelText("Build notes").parentElement?.style.fontSize ?? "";
}

function keyZoom(key: string, modifier: "ctrlKey" | "metaKey" = "ctrlKey"): () => void {
  return () => {
    fireEvent.keyDown(screen.getByLabelText("Build notes"), { key, [modifier]: true });
  };
}

function wheel(deltaY: number, ctrlKey = true): () => void {
  return () => {
    fireEvent.wheel(screen.getByLabelText("Build notes"), { ctrlKey, deltaY });
  };
}

const ZOOM_OUT_TIMES = 10;
const WHEEL_DOWN = 100;
const WHEEL_UP = -100;

describe("zoom of the notes", () => {
  it("zooms with Ctrl and +, -, 0, or the wheel, between the limits of upstream", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    openTab("Notes");
    expect(sizeAfter()).toBe("16px");
    expect(sizeAfter(keyZoom("="), keyZoom("+", "metaKey"))).toBe("18px");
    expect(sizeAfter(wheel(WHEEL_DOWN))).toBe("17px");
    expect(sizeAfter(keyZoom("0"))).toBe("16px");
    const zoomOut = Array.from({ length: ZOOM_OUT_TIMES }, () => keyZoom("-"));
    expect(sizeAfter(...zoomOut, wheel(WHEEL_UP, false))).toBe("10px");
  });

  it("keeps the zoom when the user leaves the Notes tab and opens it again", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    openTab("Notes");
    expect(sizeAfter(keyZoom("="), keyZoom("="))).toBe("18px");
    openTab("Configuration");
    openTab("Notes");
    expect(sizeAfter()).toBe("18px");
  });
});
