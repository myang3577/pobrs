import type { JSX, ReactNode } from "react";

interface SetSelectorProps {
  readonly label: string;
  readonly children: ReactNode;
}

function SetSelector({ label, children }: SetSelectorProps): JSX.Element {
  return (
    <div className="set-selector-bar">
      {label !== "" && <span>{label}</span>}
      {children}
    </div>
  );
}

export { SetSelector };
