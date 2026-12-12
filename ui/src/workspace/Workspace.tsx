import type { JSX } from "react";
import { PANELS } from "./panels";
import type { WorkspaceProps } from "./workspace-props";
import { WorkspaceProviders } from "./WorkspaceProviders";

/** The panel of the selected tab. */
function Workspace(props: WorkspaceProps): JSX.Element {
  return (
    <WorkspaceProviders build={props.build} queries={props.workbench}>
      {PANELS[props.tab](props)}
    </WorkspaceProviders>
  );
}

export { Workspace };
export type { Tab } from "./workspace-props";
