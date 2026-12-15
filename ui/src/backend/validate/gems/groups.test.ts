// Null values mirror Rust Option<T> payloads.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import { describe, expect, it } from "vitest";
import { plainGem, plainGroup } from "../../../testing/fixtures/gems";
import { parseSkillGroupView } from "./groups";

const GROUP = { ...plainGroup("", []), label: null };

function parse(fields: Readonly<Record<string, unknown>>): ReturnType<typeof parseSkillGroupView> {
  return parseSkillGroupView({ ...GROUP, ...fields }, "get_build_view", 0);
}

function parseGem(
  fields: Readonly<Record<string, unknown>>,
): ReturnType<typeof parseSkillGroupView>["gems"][number] | undefined {
  return parse({ gems: [{ ...plainGem("Tornado Shot"), ...fields }] }).gems[0];
}

describe("skill group validator", () => {
  it("reads the error of a gem and the socket matches of a group and rejects bad ones", () => {
    expect(parseGem({ err_msg: "Unrecognised gem name 'Tornado'" })?.err_msg).toBe(
      "Unrecognised gem name 'Tornado'",
    );
    expect(parseGem({})?.err_msg).toBeNull();
    expect(() => parseGem({ err_msg: 2 })).toThrow("err_msg");
    expect(parse({ socket_matches: [true, false] }).socket_matches).toStrictEqual([true, false]);
    expect(() => parse({ socket_matches: ["yes"] })).toThrow("socket_matches");
  });

  it("reads the item sockets of a group and rejects bad ones", () => {
    expect(parse({}).item_sockets).toBeNull();
    expect(parse({ item_sockets: { kind: "cannot_have_sockets" } }).item_sockets).toStrictEqual({
      kind: "cannot_have_sockets",
    });
    expect(parse({ item_sockets: { kind: "sockets", line: "R=G  B" } }).item_sockets).toStrictEqual(
      {
        kind: "sockets",
        line: "R=G  B",
      },
    );
    expect(() => parse({ item_sockets: { kind: "holes" } })).toThrow("item_sockets");
  });

  it("reads the Vaal skills and the corruption of a gem and rejects bad ones", () => {
    const vaal_skills = [{ enabled: false, name: "Vaal Grace" }];
    expect(parseGem({ corruption: "level_up", vaal_skills })).toMatchObject({
      corruption: "level_up",
      vaal_skills,
    });
    expect(() => parseGem({ corruption: "yes" })).toThrow("corruption");
    expect(() => parseGem({ vaal_skills: [{ name: "Vaal Grace" }] })).toThrow("enabled");
  });

  it("reads what grants the group and requires display_label", () => {
    const granted_by = { name: "Doom Crown" };
    const parsed = parse({ granted_by });
    expect(parsed.granted_by).toStrictEqual(granted_by);
    expect("is_persistent_buff" in parsed).toBe(false);
    expect(() => parse({ granted_by: {} })).toThrow("name");
    expect(() => parse({ display_label: undefined })).toThrow("display_label");
  });
});
