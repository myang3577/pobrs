// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import "./party.css";
import type { BuildFileCommands, PartyEdit } from "../../backend/types";
import type { JSX } from "react";
import { PartyBox } from "./PartyBox";
import { PartyControls } from "./PartyControls";
import { PartyImportForm } from "./PartyImportForm";
import type { PartyView } from "../../backend/types/config";

/** Boxes of the left column, as upstream. The others are in the right column. */
const LEFT_BOXES = new Set(["Aura", "Warcry Skills", "Link Skills"]);

interface PartyTabProps {
  /** The Party tab of the build. `undefined` without a build. */
  readonly party: PartyView | undefined;
  readonly links: Pick<BuildFileCommands, "downloadBuildLink" | "findBuildLink">;
  readonly onEdit: (edit: PartyEdit) => Promise<boolean>;
}

/** The buffs of the other members of a party: auras, curses, warcries, links, and enemy effects. */
function PartyTab({ party, links, onEdit }: PartyTabProps): JSX.Element {
  if (party === undefined) {
    return (
      <section aria-label="Party" className="tab-panel party-panel">
        <p className="muted">Import a build to add the buffs of a party.</p>
      </section>
    );
  }
  function commit(name: string, text: string): void {
    void onEdit({ name, text, type: "text" });
  }
  function column(left: boolean): JSX.Element[] {
    return (party?.boxes ?? [])
      .filter((view) => LEFT_BOXES.has(view.name) === left)
      .map((view) => (
        <PartyBox
          key={view.name}
          view={view}
          advanced={party?.show_advanced_tools ?? false}
          onCommit={commit}
        />
      ));
  }
  return (
    <section aria-label="Party" className="tab-panel party-panel">
      <p className="muted">
        A party member exports a build with &quot;Export Support&quot; on. The aura of the higher
        effect applies, and your curses come before those of a party member. The Calcs tab shows
        these effects.
      </p>
      <PartyImportForm party={party} links={links} onEdit={onEdit} />
      <PartyControls party={party} onEdit={onEdit} />
      <div className="party-columns">
        <div className="party-column">{column(true)}</div>
        <div className="party-column">{column(false)}</div>
      </div>
    </section>
  );
}

export { PartyTab };
