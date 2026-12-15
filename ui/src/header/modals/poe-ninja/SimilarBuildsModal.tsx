// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import "./poe-ninja.css";
import type { BuildView, Game, TreeGraphView } from "../../../backend/types";
import {
  defaultSimilarSelection,
  similarBuildFilters,
  similarBuildsSearch,
} from "../../../shared/poe-ninja/similar-filters";
import { leagueSlug, readLeague, writeLeague } from "./league";
import { useMemo, useState } from "react";
import { CopyButton } from "../../CopyButton";
import { FilterChecks } from "./FilterChecks";
import type { JSX } from "react";
import { Modal } from "../Modal";
import type { SimilarBuildFilters } from "../../../shared/poe-ninja/similar-filters";
import { errorMessage } from "../../../backend/ipc";
import { poeNinjaBuildsUrl } from "../../../shared/poe-ninja/builds-url";

interface SimilarBuildsModalProps {
  readonly build: BuildView;
  /** The passive tree of the build. `undefined` before the game data loads: no keystones. */
  readonly tree: TreeGraphView | undefined;
  /** Opens a poe.ninja page in the browser of the system. */
  readonly onOpenUrl: (url: string) => Promise<void>;
  readonly onClose: () => void;
}

const LEAGUE_EXAMPLES: Readonly<Record<Game, string>> = {
  poe1: "settlers",
  poe2: "vaal",
};

const NO_TREE: TreeGraphView = { edges: [], nodes: [], version: "" };

/** The poe.ninja link of the search. Empty while the league is empty. */
function linkOf(game: Game, league: string, selection: SimilarBuildFilters): string {
  const result = poeNinjaBuildsUrl(similarBuildsSearch(game, league, selection));
  if (!result.ok) {
    return "";
  }
  return result.url;
}

/** A search of poe.ninja for builds like the active build, as a link that the user opens. */
function SimilarBuildsModal({
  build,
  tree,
  onOpenUrl,
  onClose,
}: SimilarBuildsModalProps): JSX.Element {
  const { game } = build;
  const filters = useMemo(() => similarBuildFilters(build, tree ?? NO_TREE), [build, tree]);
  const [selection, setSelection] = useState(() => defaultSimilarSelection(filters));
  const [league, setLeague] = useState(() => readLeague(game));
  const [error, setError] = useState("");
  const url = linkOf(game, league, selection);

  async function open(): Promise<void> {
    setError("");
    try {
      await onOpenUrl(url);
    } catch (openError) {
      setError(errorMessage(openError));
    }
  }

  return (
    <Modal title="Similar builds on poe.ninja" className="poe-ninja-modal" onClose={onClose}>
      <label className="poe-ninja-league">
        League
        <input
          required
          value={league}
          placeholder={LEAGUE_EXAMPLES[game]}
          onChange={(event) => {
            const slug = leagueSlug(event.currentTarget.value);
            setLeague(slug);
            writeLeague(game, slug);
          }}
        />
      </label>
      <p className="muted">
        The league of the poe.ninja URL, for example <code>{LEAGUE_EXAMPLES[game]}</code> or{" "}
        <code>standard</code>. You can also paste a poe.ninja builds URL.
      </p>
      <FilterChecks filters={filters} selection={selection} onChange={setSelection} />
      <input
        readOnly
        aria-label="poe.ninja link"
        value={url}
        placeholder="Enter a league to make the link"
      />
      <p className="muted">
        The link holds only the names that you check. The app sends nothing to poe.ninja.
      </p>
      {error !== "" && (
        <p role="alert" className="banner error">
          {error}
        </p>
      )}
      <div className="modal-actions">
        <CopyButton label="link" text={url} disabled={url === ""} />
        <button
          type="button"
          disabled={url === ""}
          onClick={() => {
            void open();
          }}
        >
          Open in browser
        </button>
      </div>
    </Modal>
  );
}

export { SimilarBuildsModal };
