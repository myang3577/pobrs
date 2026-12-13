import { PANELS as BUILD_PANELS } from "./build-panels";
import { PANELS as INPUT_PANELS } from "./input-panels";
import type { JSX } from "react";
import type { WorkspaceProps } from "./props";
import { WorkspaceProviders } from "./WorkspaceProviders";

const PANELS = { ...BUILD_PANELS, ...INPUT_PANELS };

/** The panel of the selected tab. */
function Workspace(props: WorkspaceProps): JSX.Element {
  return (
    <WorkspaceProviders
      build={props.build}
      tab={props.tab}
      queries={props.workbench}
      onSetViewState={props.workbench.viewState.handleSetViewState}
    >
      {PANELS[props.tab](props)}
    </WorkspaceProviders>
  );
}

export { Workspace };
export type { Tab } from "./props";
