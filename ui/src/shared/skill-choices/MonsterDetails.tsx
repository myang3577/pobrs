import type { MonsterLibrary, MonsterOption } from "../../backend/types/skill-choices";
import type { JSX } from "react";

interface MonsterDetailsProps {
  readonly monster: MonsterOption;
  readonly library: MonsterLibrary;
}

/** Spirit that the monster reserves, as text. */
function reservationText({ library, monster }: MonsterDetailsProps): string | undefined {
  if (monster.reservation === null) {
    return undefined;
  }
  if (library === "beasts") {
    return `${monster.reservation}% Spirit`;
  }
  return `${monster.reservation} Spirit`;
}

/** Category, resistances, reservation, and areas of a monster. */
function MonsterDetails({ monster, library }: MonsterDetailsProps): JSX.Element {
  const resists = [
    monster.fire_resist,
    monster.cold_resist,
    monster.lightning_resist,
    monster.chaos_resist,
  ];
  const details = [
    monster.category,
    `Resistances ${resists.join(" / ")}`,
    reservationText({ library, monster }),
    monster.spawn_locations.join(", "),
  ].filter(Boolean);
  return <span className="muted monster-details">{details.join(" · ")}</span>;
}

export { MonsterDetails };
