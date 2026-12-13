import { describe, expect, it } from "vitest";
import { render, screen, within } from "@testing-library/react";
import { PreviewNotes } from "./PreviewNotes";
import { visibleNoteParts } from "./preview-notes";

describe(visibleNoteParts, () => {
  it("strips raw color codes while keeping colors for display text", () => {
    const parts = visibleNoteParts("Intro ^xB97123Fire^7 and ^1Alert");
    expect(parts).toStrictEqual([
      { key: 0, style: { color: "#ffffff" }, text: "Intro " },
      { key: 14, style: { color: "#B97123" }, text: "Fire" },
      { key: 20, style: { color: "#ffffff" }, text: " and " },
      { key: 27, style: { color: "#ff0000" }, text: "Alert" },
    ]);
  });

  it("returns an empty list for empty, whitespace-only, or code-only notes", () => {
    expect(visibleNoteParts("")).toStrictEqual([]);
    expect(visibleNoteParts("   \n\t  ")).toStrictEqual([]);
    expect(visibleNoteParts("^7^x8888FF  ")).toStrictEqual([]);
  });
});

describe(PreviewNotes, () => {
  it("hides the Notes section when notes are empty", () => {
    render(<PreviewNotes notes="" />);
    expect(screen.queryByRole("region", { name: "Notes" })).toBeNull();
  });

  it("hides the Notes section when notes contain only whitespace or color codes", () => {
    render(<PreviewNotes notes={"^7   \n  "} />);
    expect(screen.queryByRole("region", { name: "Notes" })).toBeNull();
  });

  it("renders read-only build notes with PoB colors and without raw codes", () => {
    render(<PreviewNotes notes={"Leveling:\n^xB97123Fire skill^7\n^1Warning"} />);
    const section = screen.getByRole("region", { name: "Notes" });

    expect(within(section).queryByRole("textbox")).toBeNull();
    expect(within(section).queryByText(/\^xB97123|\^7|\^1/u)).toBeNull();
    expect(within(section).getByText("Fire skill").style.color).toBe("rgb(185, 113, 35)");
    expect(within(section).getByText("Warning").style.color).toBe("rgb(255, 0, 0)");
    expect(section.textContent).toContain("Leveling:");
  });
});
