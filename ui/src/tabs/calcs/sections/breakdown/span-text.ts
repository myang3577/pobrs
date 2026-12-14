import type { TextSpan } from "../../../../backend/types";

/** The text of some spans without their colors. */
function spanText(spans: readonly TextSpan[]): string {
  return spans.map((span) => span.text).join("");
}

export { spanText };
