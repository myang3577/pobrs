import { createDefaultStatus, selectGame } from "./api";
import { describe, expect, it } from "vitest";
import { App } from "./App";
import { renderToStaticMarkup } from "react-dom/server";

describe("app shell", () => {
  it("switches active game cleanly between PoE 1 and PoE 2", () => {
    const initial = createDefaultStatus();
    expect(initial.active_game).toBe("poe1");

    const switched = selectGame(initial, "poe2");
    expect(switched.active_game).toBe("poe2");
    expect(switched.poe2.target_tree_version).toBe("0_5");
  });

  it("renders PoE 1 and PoE 2 switcher views", () => {
    const poe1Html = renderToStaticMarkup(<App initialStatus={createDefaultStatus("poe1")} />);
    expect(poe1Html).toContain("3_30");

    const poe2Html = renderToStaticMarkup(<App initialStatus={createDefaultStatus("poe2")} />);
    expect(poe2Html).toContain("0_5");
  });
});
