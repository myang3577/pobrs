// Indexes, zero, one, and geometry or format values read clearer as literals.

// Test mocks require async signatures without await; DOM nodes are mutable types.

import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../testing/test-support";

describe("add gem form", () => {
  it("clamps the integer fields and leaves an empty level to the Gem Options", async () => {
    const client = await renderLoadedPoe1();
    openTab("Skills");
    const addGemSpy = vi.spyOn(client, "addGem");
    fireEvent.change(screen.getByLabelText("Gem name for Main"), { target: { value: "Grace" } });
    fireEvent.change(screen.getByLabelText("Gem level for Main"), { target: { value: "" } });
    fireEvent.change(screen.getByLabelText("Gem quality for Main"), {
      target: { value: "-3.4" },
    });
    fireEvent.submit(screen.getByLabelText("Gem name for Main"));
    await vi.waitFor(() => {
      expect(addGemSpy).toHaveBeenCalledWith({ groupIndex: 0, nameSpec: "Grace", quality: 0 });
    });
  });
});
