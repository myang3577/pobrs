// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import { useState } from "react";

const MOD_BROWSER_HELP = [
  "This menu currently contains supported mod lines from tree nodes and item modifiers only.",
  "This menu is not a representation of what PoB can parse, and this is only a limited list of mods. Additionally, some mods might be local to items and might not function in custom modifiers.",
  "A mod being supported does not necessarily mean that it will be included in calculations, and only means that the mod parser accepts it.",
].join("\n\n");

/** Centered `?` help button with upstream's Mod Browser caveat tooltip. */
function ModBrowserHelp(): JSX.Element {
  const [showHelp, setShowHelp] = useState(false);
  function openHelp(): void {
    setShowHelp(true);
  }
  function closeHelp(): void {
    setShowHelp(false);
  }
  return (
    <div className="mod-browser-help">
      <button
        type="button"
        aria-label="Mod Browser help"
        title={MOD_BROWSER_HELP}
        onMouseEnter={openHelp}
        onMouseLeave={closeHelp}
        onFocus={openHelp}
        onBlur={closeHelp}
      >
        ?
      </button>
      {showHelp && (
        <div className="mod-browser-help-tooltip" role="tooltip">
          {MOD_BROWSER_HELP}
        </div>
      )}
    </div>
  );
}

export { MOD_BROWSER_HELP, ModBrowserHelp };
