// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { SavedLists, SearchList } from "./saved/use-saved-finder";
import type { JSX } from "react";

const DESIRED_TITLE = [
  "This contains a list of your desired nodes along with their primary, secondary, and minimum weights.",
  "This list can be updated manually or by selecting the node you want to update via the search dropdown list and then moving the node weight sliders.",
].join("\n");

const FALLBACK_TITLE = [
  "This contains a list of your fallback nodes along with their primary, secondary, and minimum weights.",
  "This list can be updated manually or by selecting the node you want to update via the search dropdown list and then moving the node weight sliders.",
  "Fallback node weights are only used when no matching entry exists in the desired nodes list, allowing you to override or disable specific automatic weights.",
  "Fallback node weights typically contain automatically generated stat weights based on your current build.",
  "Any manual changes made to your fallback nodes are lost when you click the generate button, as it completely replaces them.",
].join("\n");

const LIST_NAMES: Readonly<Record<SearchList, string>> = {
  desired: "Desired Nodes",
  fallback: "Fallback Nodes",
};

const LISTS: readonly (readonly [SearchList, string, string])[] = [
  ["desired", LIST_NAMES.desired, DESIRED_TITLE],
  ["fallback", LIST_NAMES.fallback, FALLBACK_TITLE],
];

/**
 * The `Desired Nodes` and `Fallback Nodes` buttons over the text of the shown list. Each line is
 * `id, primary weight, secondary weight, minimum weight`.
 */
function TimelessSearchLists({
  shown,
  onShow,
  lists,
}: {
  readonly shown: SearchList;
  readonly onShow: (list: SearchList) => void;
  readonly lists: Pick<SavedLists, "lists" | "setList">;
}): JSX.Element {
  return (
    <div className="timeless-lists">
      <div className="timeless-list-buttons">
        {LISTS.map(([list, name, title]) => (
          <button
            key={list}
            type="button"
            title={title}
            aria-pressed={list === shown}
            onClick={() => {
              onShow(list);
            }}
          >
            {name}
          </button>
        ))}
      </div>
      <textarea
        aria-label={LIST_NAMES[shown]}
        value={lists.lists[shown]}
        spellCheck={false}
        onChange={(event) => {
          lists.setList(shown, event.currentTarget.value);
        }}
      />
    </div>
  );
}

export { TimelessSearchLists };
