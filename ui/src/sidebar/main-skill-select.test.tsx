import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { MainSkillSelect } from "./MainSkillSelect";
import { buildWithCrown } from "../testing/fixtures/crown";
import { withGrantedGroups } from "../backend/mock-build/gems/granted-groups";

describe("main skill selector", () => {
  it("lists the group of an item by its skill and selects it", () => {
    const onSelect = vi.fn<(group: number) => void>();
    const build = withGrantedGroups(buildWithCrown("poe1"));
    render(<MainSkillSelect build={build} onSelect={onSelect} />);

    const select = screen.getByLabelText<HTMLSelectElement>("Main skill");
    const envy = within(select).getByRole<HTMLOptionElement>("option", { name: "Envy (Helmet)" });
    fireEvent.change(select, { target: { value: envy.value } });
    expect(onSelect).toHaveBeenCalledWith(build.skills.length);
  });
});
