import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import type { ClusterNotablePosition } from "../../../../../backend/types";
import { ClusterPositions } from "./ClusterPositions";

const POSITIONS: readonly ClusterNotablePosition[] = [
  { name: "Adrenaline", place: "Back" },
  { name: "Wizardry", place: "Front" },
];
const NONE: readonly ClusterNotablePosition[] = [];

describe(ClusterPositions, () => {
  it("lists each notable with its place under the upstream label", () => {
    render(<ClusterPositions positions={POSITIONS} />);
    expect(screen.getByText("Notable positions (relative to entrance):")).toBeDefined();
    const rows = screen.getAllByRole("listitem").map((row) => row.textContent);
    expect(rows).toStrictEqual(["Back: Adrenaline", "Front: Wizardry"]);
  });

  it("shows nothing without positions", () => {
    const { container } = render(<ClusterPositions positions={NONE} />);
    expect(container.firstChild).toBeNull();
  });
});
