// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ComponentProps, JSX } from "react";
import type { Game, GemView } from "../../../backend/types";
import { GemRow } from "./GemRow";
import { withKeys } from "../../with-keys";

type GemRowHandlers = Pick<
  ComponentProps<typeof GemRow>,
  "onEditNote" | "onRemoveGem" | "onSetGemSkillPart" | "onToggleGem" | "onUpdateGem"
>;

interface GemListProps extends GemRowHandlers {
  readonly game: Game;
  readonly gems: readonly GemView[];
  readonly groupIndex: number;
}

/** The gems of a skill group, one row each. */
function GemList(props: GemListProps): JSX.Element {
  const { game, gems, groupIndex } = props;
  return (
    <ul>
      {withKeys(gems, (gem) => gem.name_spec).map(({ key, item: gem }, gemIndex) => (
        <GemRow
          key={key}
          game={game}
          gem={gem}
          groupIndex={groupIndex}
          gemIndex={gemIndex}
          onToggleGem={props.onToggleGem}
          onUpdateGem={props.onUpdateGem}
          onSetGemSkillPart={props.onSetGemSkillPart}
          onRemoveGem={props.onRemoveGem}
          onEditNote={props.onEditNote}
        />
      ))}
    </ul>
  );
}

export { GemList };
