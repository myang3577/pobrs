// The socket rows mirror the JSON of the Rust command, with null for an empty socket.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { ComparedJewel } from "./ComparedJewel";

const RUBY = {
  id: 4,
  raw: "Rarity: MAGIC\nRuby of Life\nCrimson Jewel\n+5 to maximum Life",
  title: "Ruby",
};
const COBALT = {
  id: 9,
  raw: "Rarity: MAGIC\nCobalt of Mana\nCobalt Jewel\n+5 to maximum Mana",
  title: "Cobalt",
};
const JEWELS = {
  items: [RUBY],
  sockets: [
    { item_id: 4, item_title: "Ruby", node_id: 10, node_name: "Socket" },
    { item_id: null, item_title: null, node_id: 20, node_name: "Socket" },
  ],
};

describe("jewel of the compared build in a socket tooltip", () => {
  it("shows another jewel of the compared build", () => {
    render(<ComparedJewel nodeId={10} jewels={JEWELS} own={COBALT} />);
    expect(screen.getByText("Compared build:")).toBeInstanceOf(HTMLElement);
    expect(screen.getByLabelText("Jewel of the compared build")).toBeInstanceOf(HTMLElement);
  });

  it("shows nothing for the same jewel or a socket that the compared build lacks", () => {
    const { container } = render(<ComparedJewel nodeId={10} jewels={JEWELS} own={RUBY} />);
    expect(container.textContent).toBe("");
    render(<ComparedJewel nodeId={30} jewels={JEWELS} own={RUBY} />);
    expect(screen.queryByText(/Compared build/u)).toBeNull();
  });

  it("shows nothing when the active build has no jewel, as the title shows the compared jewel", () => {
    const { container } = render(<ComparedJewel nodeId={10} jewels={JEWELS} own={undefined} />);
    expect(container.textContent).toBe("");
  });

  it("shows an empty socket of the compared build", () => {
    render(<ComparedJewel nodeId={20} jewels={JEWELS} own={RUBY} />);
    expect(screen.getByText("Compared build: (empty socket)")).toBeInstanceOf(HTMLElement);
  });
});
