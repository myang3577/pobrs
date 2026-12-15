// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Null mirrors Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

import type { SkillGroupView, UpdateSkillGroupInput } from "../../../backend/types";
import { useRef, useState } from "react";
import type { JSX } from "react";

/** Upstream `groupLabel` takes at most 50 characters. */
const LABEL_MAX_LENGTH = 50;

interface GroupLabelInputProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly onUpdateGroup: (input: UpdateSkillGroupInput) => Promise<boolean>;
}

/** A blank label clears it. */
function normalizeText(raw: string): string | null {
  const trimmed = raw.trim();
  if (trimmed === "") {
    return null;
  }
  return trimmed;
}

/** The label of the group (`groupLabel`), alone on the first row. It saves on blur or Enter. */
function GroupLabelInput({
  group,
  groupIndex,
  groupTitle,
  onUpdateGroup,
}: GroupLabelInputProps): JSX.Element {
  const savedLabel = group.label ?? "";
  const [labelDraft, setLabelDraft] = useState(savedLabel);
  const pendingLabelRef = useRef<string | null | undefined>(undefined);

  async function commitLabel(): Promise<void> {
    const next = normalizeText(labelDraft);
    setLabelDraft(next ?? "");
    if (next === group.label || pendingLabelRef.current === next) {
      return;
    }
    pendingLabelRef.current = next;
    const ok = await onUpdateGroup({ groupIndex, label: next });
    pendingLabelRef.current = undefined;
    if (!ok) {
      setLabelDraft(savedLabel);
    }
  }

  return (
    <input
      type="text"
      aria-label={`Label of ${groupTitle}`}
      className="group-label-input"
      value={labelDraft}
      placeholder="Label"
      maxLength={LABEL_MAX_LENGTH}
      onChange={(event) => {
        setLabelDraft(event.target.value);
      }}
      onBlur={() => {
        void commitLabel();
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          void commitLabel();
        }
      }}
    />
  );
}

export { GroupLabelInput };
