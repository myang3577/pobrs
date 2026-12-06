import type { BuildDiff, BuildView } from "../../../backend/types";
import { DiffTabs } from "./DiffTabs";
import type { JSX } from "react";
import { Modal } from "../Modal";
import { useBuildDiff } from "./use-build-diff";

interface BuildCompareModalProps {
  /** Name of the saved build that is the target of the diff. */
  readonly name: string;
  /** The active build. A change requests the diff again. */
  readonly build: BuildView;
  readonly compare: (name: string) => Promise<BuildDiff>;
  readonly onClose: () => void;
}

/** Structural diff of the active build and a saved build, with loading and error states. */
function BuildCompareModal({ name, build, compare, onClose }: BuildCompareModalProps): JSX.Element {
  const state = useBuildDiff(compare, name, build);
  return (
    <Modal title={`Compare with ${name}`} onClose={onClose}>
      {state.status === "loading" && <p role="status">Comparing builds…</p>}
      {state.status === "error" && (
        <p role="alert" className="banner error">
          {state.message}
        </p>
      )}
      {state.status === "ready" && <DiffTabs diff={state.diff} name={name} />}
    </Modal>
  );
}

export { BuildCompareModal };
