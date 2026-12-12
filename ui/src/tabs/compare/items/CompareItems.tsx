// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, react-perf/jsx-no-new-object-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CompareViewProps } from "../compare-view-props";
import { ItemPreviews } from "./hover/ItemPreviews";
import { ItemRowList } from "./ItemRowList";
import type { JSX } from "react";
import { SideSetSelects } from "./SideSetSelects";
import { useCompareItems } from "./use-compare-items";

const NO_ROWS = 0;

/**
 * The Items view of upstream `CompareTab:DrawItems`: the items of each slot of both builds, the
 * item and tree sets of each build, the tree jewels, and the copies of compared items.
 */
function CompareItems(props: CompareViewProps): JSX.Element {
  const { primary, compared, primaryLabel, comparedLabel } = props;
  const state = useCompareItems(props);
  return (
    <section aria-label="Compared items" className="compare-items">
      <label className="checkbox">
        <input
          type="checkbox"
          checked={state.expanded}
          onChange={(event) => {
            state.setExpanded(event.target.checked);
          }}
        />
        Expanded mode
      </label>
      <div className="compare-columns">
        <h3 className="compare-added">{primaryLabel}</h3>
        <h3>{comparedLabel}</h3>
      </div>
      <SideSetSelects
        label="Item set"
        primary={{
          active: primary.active_item_set,
          onSelect: (id) => {
            state.selectItemSet(true, id);
          },
          sets: primary.item_sets,
        }}
        compared={{
          active: compared.active_item_set,
          onSelect: (id) => {
            state.selectItemSet(false, id);
          },
          sets: compared.item_sets,
        }}
      />
      <ItemRowList
        rows={state.equipment}
        label="Equipment"
        expanded={state.expanded}
        primary={primary}
        compared={compared}
        copy={state.copy}
        socket={state.socketHover}
        onPreview={state.handlePreview}
        onHide={state.handleHidePreview}
      />
      <SideSetSelects
        label="Tree set"
        primary={{
          active: primary.active_spec,
          onSelect: (id) => {
            state.selectTreeSet(true, id);
          },
          sets: primary.tree_specs,
        }}
        compared={{
          active: compared.active_spec,
          onSelect: (id) => {
            state.selectTreeSet(false, id);
          },
          sets: compared.tree_specs,
        }}
      />
      {state.jewels.length !== NO_ROWS && (
        <>
          <h4>-- Jewels --</h4>
          <ItemRowList
            rows={state.jewels}
            label="Jewels"
            expanded={state.expanded}
            primary={primary}
            compared={compared}
            copy={state.copy}
            socket={state.socketHover}
            onPreview={state.handlePreview}
            onHide={state.handleHidePreview}
          />
        </>
      )}
      <ItemPreviews state={state} build={primary} workbench={props.workbench} />
    </section>
  );
}

export { CompareItems };
