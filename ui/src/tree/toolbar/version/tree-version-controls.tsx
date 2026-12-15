// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { ReactNode } from "react";
import { TreeConvertBar } from "./TreeConvertBar";
import { TreeVersionSelect } from "./TreeVersionSelect";
import type { TreeVersions } from "../../../backend/types";

/** The tree versions of the build and the conversion of its specs. */
interface TreeVersionControls {
  readonly versions: TreeVersions;
  /** Converts the active spec to `version`. With `keepOriginal` the old spec stays. */
  readonly handleConvert: (version: string, keepOriginal: boolean) => Promise<boolean>;
  /** Converts each spec of another version to `version`. */
  readonly handleConvertAll: (version: string) => void;
}

/** "Version:" and the tree version drop-down of the upstream `TreeTab` bar. */
function versionSelectOf(controls: TreeVersionControls | undefined): ReactNode {
  if (controls === undefined) {
    return undefined;
  }
  return (
    <>
      <span>Version:</span>
      <TreeVersionSelect
        versions={controls.versions}
        ariaLabel="Tree version"
        onConvert={(version, keepOriginal) => {
          void controls.handleConvert(version, keepOriginal);
        }}
      />
    </>
  );
}

/**
 * The bar above the tree bar while the active spec uses an older tree. `onConverted` opens the
 * "Tree Converted" message.
 */
function convertBarOf(
  controls: TreeVersionControls | undefined,
  onConverted: (label: string) => void,
): ReactNode {
  if (controls === undefined) {
    return undefined;
  }
  return (
    <TreeConvertBar
      versions={controls.versions}
      onConvert={controls.handleConvert}
      onConvertAll={controls.handleConvertAll}
      onConverted={onConverted}
    />
  );
}

export { convertBarOf, versionSelectOf };
export type { TreeVersionControls };
