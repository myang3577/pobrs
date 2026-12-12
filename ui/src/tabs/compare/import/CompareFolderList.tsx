// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, SavedBuildEntry } from "../../../backend/types";
import { useEffect, useState } from "react";
import type { JSX } from "react";
import type { SavedBuilds } from "../../../state/saved-builds/use-saved-builds";

interface CompareFolderListProps {
  readonly game: Game;
  readonly savedBuilds: SavedBuilds;
  /** Imports the saved build at the path. */
  readonly onOpen: (path: string) => void;
}

const LIST_ROWS = 12;

/** Saved builds of `game` whose path or class has every word of `search`. */
function matchingBuilds(
  builds: readonly SavedBuildEntry[],
  game: Game,
  search: string,
): readonly SavedBuildEntry[] {
  const words = search.toLowerCase().split(/\s+/u).filter(Boolean);
  return builds.filter((build) => {
    const text = [build.path, build.class_name, build.ascend_class_name].join(" ").toLowerCase();
    return build.game === game && words.every((word) => text.includes(word));
  });
}

/** The saved builds of "Import from Folder", with a search and an Open button. */
function CompareFolderList({ game, savedBuilds, onOpen }: CompareFolderListProps): JSX.Element {
  const [builds, setBuilds] = useState<readonly SavedBuildEntry[]>([]);
  const [search, setSearch] = useState("");
  const [selected, setSelected] = useState("");
  const { list, version } = savedBuilds;
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      const next = await list();
      if (current) {
        setBuilds(next.builds);
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [list, version]);
  const shown = matchingBuilds(builds, game, search);
  return (
    <div className="compare-folder">
      <input
        aria-label="Search saved builds"
        placeholder="Search"
        value={search}
        onChange={(event) => {
          setSearch(event.target.value);
        }}
      />
      <select
        aria-label="Saved builds"
        size={LIST_ROWS}
        value={selected}
        onChange={(event) => {
          setSelected(event.target.value);
        }}
        onDoubleClick={() => {
          if (selected !== "") {
            onOpen(selected);
          }
        }}
      >
        {shown.map((build) => (
          <option key={build.path} value={build.path}>
            {build.path}
          </option>
        ))}
      </select>
      <button
        type="button"
        disabled={selected === ""}
        onClick={() => {
          onOpen(selected);
        }}
      >
        Open
      </button>
    </div>
  );
}

export { CompareFolderList };
