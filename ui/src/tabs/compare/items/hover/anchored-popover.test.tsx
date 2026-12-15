// Pixel positions read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { AnchoredPopover } from "./AnchoredPopover";

const ANCHOR = new DOMRect(300, 200, 100, 20);

/** The position of a popover at `placement`, after which it unmounts. */
function positionAt(placement: "above" | "beside" | "left"): readonly string[] {
  const { unmount } = render(
    <AnchoredPopover anchor={ANCHOR} placement={placement} label="Preview">
      card
    </AnchoredPopover>,
  );
  const { style } = screen.getByRole("complementary", { name: "Preview" });
  const position = [style.left, style.top];
  unmount();
  return position;
}

describe(AnchoredPopover, () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("floats beside, left of, or above the hovered element", () => {
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(150);
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(80);
    vi.stubGlobal("innerWidth", 1000);
    vi.stubGlobal("innerHeight", 800);
    expect([positionAt("beside"), positionAt("left"), positionAt("above")]).toStrictEqual([
      ["404px", "200px"],
      ["146px", "200px"],
      ["300px", "120px"],
    ]);
    vi.unstubAllGlobals();
  });

  it("goes left of the element when the right side has no room", () => {
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(80);
    vi.stubGlobal("innerWidth", 1000);
    vi.stubGlobal("innerHeight", 800);
    expect(positionAt("beside")).toStrictEqual(["0px", "200px"]);
    vi.unstubAllGlobals();
  });
});
