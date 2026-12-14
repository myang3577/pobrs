// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Tauri IPC takes JSON null for "keep the current set".
/* oxlint-disable unicorn/no-null */

// The options of each spec list are new on each render, as the specs of the builds change.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView } from "../../../backend/types";
import type { CompareViewProps } from "../compare-view-props";
import { HeaderSelect } from "../../../header/HeaderSelect";
import type { JSX } from "react";
import { TreeVersionSelect } from "../../../tree/toolbar/version/TreeVersionSelect";

interface CompareTreeHeaderProps extends Pick<
  CompareViewProps,
  | "compared"
  | "comparedLabel"
  | "index"
  | "onEditCompared"
  | "primary"
  | "primaryLabel"
  | "workbench"
> {
  readonly overlay: boolean;
  readonly onOverlayChange: (overlay: boolean) => void;
}

function specOptions(
  build: BuildView,
): readonly { readonly label: string; readonly value: string }[] {
  return build.tree_specs.map((spec) => ({ label: spec.title, value: String(spec.id) }));
}

/**
 * The tree sets and tree versions of both builds, "Overlay comparison", "Copy tree", and "Copy and
 * use".
 */
function CompareTreeHeader(props: CompareTreeHeaderProps): JSX.Element {
  const { compared, index, overlay, primary, workbench } = props;
  const { edits } = workbench;
  const hasSpec = compared.tree_specs.some((spec) => spec.id === compared.active_spec);
  return (
    <div className="compare-bar" role="group" aria-label="Compared trees">
      <HeaderSelect
        label={props.primaryLabel}
        ariaLabel="Tree set of the active build"
        value={String(primary.active_spec)}
        options={specOptions(primary)}
        onChange={(value) => {
          void edits.handleSetActiveSpec(Number(value));
        }}
      />
      {primary.tree_versions !== null && (
        <TreeVersionSelect
          versions={primary.tree_versions}
          ariaLabel="Tree version of the active build"
          onConvert={(version, keepOriginal) => {
            void edits.handleConvertTreeSpec(version, keepOriginal);
          }}
        />
      )}
      <HeaderSelect
        label={props.comparedLabel}
        ariaLabel="Tree set of the compared build"
        value={String(compared.active_spec)}
        options={specOptions(compared)}
        onChange={(value) => {
          const selection = {
            config_set: null,
            item_set: null,
            skill_set: null,
            tree_spec: Number(value),
          };
          void props.onEditCompared({ kind: "sets", selection });
        }}
      />
      {compared.tree_versions !== null && (
        <TreeVersionSelect
          versions={compared.tree_versions}
          ariaLabel="Tree version of the compared build"
          onConvert={(version, keepOriginal) => {
            void props.onEditCompared({
              keep_original: keepOriginal,
              kind: "convert_tree_spec",
              version,
            });
          }}
        />
      )}
      <button
        type="button"
        disabled={!hasSpec}
        onClick={() => {
          void edits.handleCopyComparedSpec(index, false);
        }}
      >
        Copy tree
      </button>
      <button
        type="button"
        disabled={!hasSpec}
        onClick={() => {
          void edits.handleCopyComparedSpec(index, true);
        }}
      >
        Copy and use
      </button>
      <label className="header-field">
        <input
          type="checkbox"
          checked={overlay}
          onChange={(event) => {
            props.onOverlayChange(event.target.checked);
          }}
        />
        Overlay comparison
      </label>
    </div>
  );
}

export { CompareTreeHeader };
