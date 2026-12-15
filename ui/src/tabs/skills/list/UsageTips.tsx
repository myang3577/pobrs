// Visible Usage Tips block directly below the Socket Groups list (`SkillsTab.lua:114-122`).

import type { JSX } from "react";

const USAGE_TIPS = [
  "You can copy/paste socket groups using Ctrl+C and Ctrl+V.",
  "Ctrl + Click to enable/disable socket groups.",
  "Ctrl + Right click to include/exclude in FullDPS calculations.",
  "Right click to set as the Main skill group.",
] as const;

/** The 5-line Usage Tips block directly below the Socket Groups list, matching upstream. */
function UsageTips(): JSX.Element {
  return (
    <div className="skills-usage-tips">
      <p className="skills-usage-tips-heading">Usage Tips:</p>
      <ul>
        {USAGE_TIPS.map((tip) => (
          <li key={tip}>- {tip}</li>
        ))}
      </ul>
    </div>
  );
}

export { UsageTips };
