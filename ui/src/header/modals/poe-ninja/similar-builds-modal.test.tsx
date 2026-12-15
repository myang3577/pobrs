import type { BuildView, GemView } from "../../../backend/types";
import { afterEach, describe, expect, it, vi } from "vitest";
import { demoBuild, demoTree } from "../../../backend/mock-demo";
import { fireEvent, render, screen } from "@testing-library/react";
import { PoeNinjaButton } from "./PoeNinjaButton";
import { SimilarBuildsModal } from "./SimilarBuildsModal";
import { plainGem } from "../../../testing/fixtures/gems";

type OpenUrl = (url: string) => Promise<void>;

const BRUTALITY: GemView = { ...plainGem("Brutality"), is_support: true };

/** The PoE 1 demo build (Juggernaut, main skill Cleave) with a Brutality support gem. */
function buildWithSupport(): BuildView {
  const build = demoBuild("poe1", true);
  const [main, ...others] = build.skills;
  if (main === undefined) {
    throw new Error("the demo build has no skill group");
  }
  return { ...build, skills: [{ ...main, gems: [...main.gems, BRUTALITY] }, ...others] };
}

function renderModal(
  build: BuildView,
  onOpenUrl: OpenUrl = vi.fn<OpenUrl>(),
): ReturnType<typeof render> {
  return render(
    <SimilarBuildsModal
      build={build}
      tree={demoTree(build.game)}
      onOpenUrl={onOpenUrl}
      onClose={vi.fn<() => void>()}
    />,
  );
}

function leagueInput(): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("textbox", { name: "League" });
}

function linkValue(): string {
  return screen.getByRole<HTMLInputElement>("textbox", { name: "poe.ninja link" }).value;
}

function check(name: string): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("checkbox", { name });
}

afterEach(() => {
  localStorage.clear();
});

describe(SimilarBuildsModal, () => {
  it("checks the class and main skill, hides empty groups, and disables the link without a league", () => {
    renderModal(buildWithSupport());
    const checks = ["Juggernaut", "Cleave", "Brutality Support"].map((name) => check(name).checked);
    expect(checks).toStrictEqual([true, true, false]);
    expect(
      screen.getAllByRole("group").map((group) => group.querySelector("legend")?.textContent),
    ).toStrictEqual(["Class/Ascendancy", "Main skill", "Supports"]);
    expect(linkValue()).toBe("");
    const disabled = ["Copy link", "Open in browser"].map(
      (name) => screen.getByRole<HTMLButtonElement>("button", { name }).disabled,
    );
    expect(disabled).toStrictEqual([true, true]);
  });

  it("updates the link when the league or a check changes", () => {
    renderModal(buildWithSupport());
    fireEvent.change(leagueInput(), { target: { value: "settlers" } });
    expect(linkValue()).toBe("https://poe.ninja/builds/settlers?class=Juggernaut&skills=Cleave");

    fireEvent.click(check("Brutality Support"));
    fireEvent.click(check("Juggernaut"));
    expect(linkValue()).toBe("https://poe.ninja/builds/settlers?skills=Cleave,Brutality%20Support");
    fireEvent.click(check("Cleave"));
    expect(linkValue()).toBe("https://poe.ninja/builds/settlers?skills=Brutality%20Support");
  });

  it("takes the league from a pasted poe.ninja builds URL", () => {
    renderModal(demoBuild("poe2", true));
    fireEvent.change(leagueInput(), {
      target: { value: "https://poe.ninja/poe2/builds/vaal?class=Abyssal+Lich" },
    });
    expect(leagueInput().value).toBe("vaal");
    expect(linkValue()).toMatch(/^https:\/\/poe\.ninja\/poe2\/builds\/vaal\?/u);
  });

  it("remembers the last league of each game", () => {
    const first = renderModal(demoBuild("poe1", true));
    fireEvent.change(leagueInput(), { target: { value: "settlers" } });
    first.unmount();

    const poe2 = renderModal(demoBuild("poe2", true));
    expect(leagueInput().value).toBe("");
    poe2.unmount();

    renderModal(demoBuild("poe1", true));
    expect(leagueInput().value).toBe("settlers");
  });

  it("uses inline check labels and marks the dialog for inner filter scrolling", () => {
    renderModal(buildWithSupport());
    expect(check("Juggernaut").closest("label")?.classList.contains("check")).toBe(true);
    expect(
      screen
        .getByRole("dialog", { name: "Similar builds on poe.ninja" })
        .classList.contains("poe-ninja-modal"),
    ).toBe(true);
  });

  it("opens the link in the browser and shows an error of the backend", async () => {
    const onOpenUrl = vi
      .fn<OpenUrl>()
      .mockResolvedValueOnce()
      .mockRejectedValueOnce(new Error("no browser"));
    renderModal(demoBuild("poe1", true), onOpenUrl);
    fireEvent.change(leagueInput(), { target: { value: "standard" } });

    fireEvent.click(screen.getByRole("button", { name: "Open in browser" }));
    expect(onOpenUrl).toHaveBeenCalledExactlyOnceWith(
      "https://poe.ninja/builds/standard?class=Juggernaut&skills=Cleave",
    );
    fireEvent.click(screen.getByRole("button", { name: "Open in browser" }));
    await expect(screen.findByRole("alert")).resolves.toHaveProperty("textContent", "no browser");
  });
});

describe(PoeNinjaButton, () => {
  it("is disabled without a build and opens the dialog with one", () => {
    const { rerender } = render(
      <PoeNinjaButton build={undefined} tree={undefined} onOpenUrl={vi.fn<OpenUrl>()} />,
    );
    const button = screen.getByRole<HTMLButtonElement>("button", { name: "poe.ninja" });
    expect(button.disabled).toBe(true);

    rerender(
      <PoeNinjaButton
        build={demoBuild("poe1", true)}
        tree={undefined}
        onOpenUrl={vi.fn<OpenUrl>()}
      />,
    );
    fireEvent.click(button);
    expect(screen.getByRole("dialog", { name: "Similar builds on poe.ninja" })).toBeInstanceOf(
      HTMLElement,
    );
  });
});
