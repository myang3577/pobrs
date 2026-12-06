// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, TreeJewelSocketView } from "../../../backend/types";
import type { JSX, SyntheticEvent } from "react";
import type { ClusterCrafterHandlers } from "../cluster/ClusterJewelLauncher";
import { ClusterJewelLauncher } from "../cluster/ClusterJewelLauncher";
import { useState } from "react";

const TEXTAREA_ROWS = 4;

interface AddPoolItemFormProps {
  readonly clusterCrafter?: ClusterCrafterHandlers | undefined;
  readonly game: Game;
  readonly jewelSockets?: readonly TreeJewelSocketView[] | undefined;
  readonly loaded?: boolean | undefined;
  readonly disabled: boolean;
  readonly onAddItem: (rawText: string) => Promise<boolean>;
}

function jewelTemplateForGame(game: Game): string {
  if (game === "poe2") {
    return "Rarity: RARE\nNew Jewel\nSapphire\n+10 to Strength";
  }
  return "Rarity: RARE\nNew Jewel\nCobalt Jewel\n+10 to Strength";
}

const EMPTY_SOCKETS: readonly TreeJewelSocketView[] = [];

/** Form for adding an unequipped item or tree jewel to the build item pool. */
function AddPoolItemForm({
  clusterCrafter,
  game,
  jewelSockets = EMPTY_SOCKETS,
  loaded = false,
  disabled,
  onAddItem,
}: AddPoolItemFormProps): JSX.Element {
  const [rawText, setRawText] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [clusterOpen, setClusterOpen] = useState(false);
  const showClusterTrigger = game === "poe1" && loaded && clusterCrafter !== undefined;

  async function handleSubmit(event: SyntheticEvent): Promise<void> {
    event.preventDefault();
    if (disabled || submitting || rawText.trim() === "") {
      return;
    }
    setSubmitting(true);
    try {
      const ok = await onAddItem(rawText);
      if (ok) {
        setRawText("");
      }
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <>
      <form
        className="pool-add-form"
        aria-label="Add item to pool"
        onSubmit={(event) => {
          void handleSubmit(event);
        }}
      >
        <div className="form-row">
          <button
            type="button"
            disabled={disabled || submitting}
            onClick={() => {
              setRawText(jewelTemplateForGame(game));
            }}
          >
            New Jewel Template
          </button>
          <button type="submit" disabled={disabled || submitting || rawText.trim() === ""}>
            Add to pool
          </button>
          {showClusterTrigger && (
            <button
              type="button"
              disabled={disabled || submitting}
              onClick={() => {
                setClusterOpen(true);
              }}
            >
              Craft Cluster Jewel
            </button>
          )}
        </div>
        <textarea
          aria-label="Pool item text"
          rows={TEXTAREA_ROWS}
          value={rawText}
          disabled={disabled || submitting}
          placeholder="Paste unequipped item or tree jewel text..."
          onChange={(event) => {
            setRawText(event.target.value);
          }}
        />
      </form>
      <ClusterJewelLauncher
        clusterCrafter={clusterCrafter}
        game={game}
        jewelSockets={jewelSockets}
        loaded={loaded}
        open={clusterOpen}
        onClose={() => {
          setClusterOpen(false);
        }}
      />
    </>
  );
}

export { AddPoolItemForm };
