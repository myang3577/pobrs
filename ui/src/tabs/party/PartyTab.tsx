// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import "./party.css";
import type { PartyBoxView, PartyView } from "../../backend/types/config";
import type { ImportCodeLinks } from "../import/code/use-import-code";
import type { JSX } from "react";
import { PartyBox } from "./PartyBox";
import { PartyControls } from "./PartyControls";
import type { PartyEdit } from "../../backend/types";
import { PartyImportForm } from "./PartyImportForm";
import { useState } from "react";

/**
 * The boxes of a column of upstream, from the top, and the box that grows when no box of the
 * column has the focus.
 */
interface PartyColumn {
  readonly names: readonly string[];
  readonly grows: string;
}

const LEFT_COLUMN: PartyColumn = { grows: "Aura", names: ["Aura", "Warcry Skills", "Link Skills"] };
const RIGHT_COLUMN: PartyColumn = {
  grows: "Curse",
  names: ["PartyMemberStats", "EnemyConditions", "EnemyMods", "Curse"],
};

const NOTES = `To import a build it must be exported with "Export support" enabled in the import/export tab
Auras with the highest effect will take priority, your curses will take priority over a support's

All of these effects can be found in the Calcs tab`;

interface PartyTabProps {
  /** The Party tab of the build. `undefined` without a build. */
  readonly party: PartyView | undefined;
  readonly links: ImportCodeLinks;
  readonly onEdit: (edit: PartyEdit) => Promise<boolean>;
}

/** The buffs of the other members of a party: auras, curses, warcries, links, and enemy effects. */
function PartyTab({ party, links, onEdit }: PartyTabProps): JSX.Element {
  // The box with the focus. In the advanced view, it grows, as in upstream.
  const [focused, setFocused] = useState<string>();
  if (party === undefined) {
    return (
      <section aria-label="Party" className="tab-panel party-panel">
        <p className="muted">Import a build to add the buffs of a party.</p>
      </section>
    );
  }
  const { boxes, show_advanced_tools: advanced } = party;
  function commit(name: string, text: string): void {
    void onEdit({ name, text, type: "text" });
  }
  function column({ names, grows }: PartyColumn): JSX.Element[] {
    let growing = grows;
    if (focused !== undefined && names.includes(focused)) {
      growing = focused;
    }
    return names
      .map((name) => boxes.find((view) => view.name === name))
      .filter((view): view is PartyBoxView => view !== undefined)
      .map((view) => (
        <PartyBox
          key={view.name}
          view={view}
          advanced={advanced}
          grows={view.name === growing}
          onFocusChange={(name) => {
            setFocused(name);
          }}
          onCommit={commit}
        />
      ));
  }
  return (
    <section aria-label="Party" className="tab-panel party-panel">
      <div className="party-columns">
        <div className="party-column">
          <p className="party-notes">{NOTES}</p>
          <PartyImportForm party={party} links={links} onEdit={onEdit} />
          <PartyControls party={party} onEdit={onEdit} />
          {column(LEFT_COLUMN)}
        </div>
        <div className="party-column">{column(RIGHT_COLUMN)}</div>
      </div>
    </section>
  );
}

export { PartyTab };
