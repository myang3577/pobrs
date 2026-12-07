// @vitest-environment jsdom

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it } from "vitest";
import { renderHook, waitFor } from "@testing-library/react";
import { useGameList } from "./use-game-list";

async function listOld(): Promise<readonly string[]> {
  await Promise.resolve();
  return ["old"];
}

describe(useGameList, () => {
  it("drops the list of old data when the data of the game unloads", async () => {
    const { result, rerender } = renderHook(
      ({ loaded }) => useGameList(listOld, "poe1", { enabled: true, loaded }),
      { initialProps: { loaded: true } },
    );
    await waitFor(() => {
      expect(result.current.status).toBe("ready");
    });
    rerender({ loaded: false });
    rerender({ loaded: true });
    expect(result.current.status).toBe("loading");
    expect(result.current.items).toStrictEqual([]);
    await waitFor(() => {
      expect(result.current.status).toBe("ready");
    });
  });
});
