// Case-insensitive Lua pattern matching (`CalcsTab:SearchMatch`).

const LUA_CLASSES: ReadonlyMap<string, string> = new Map([
  ["a", "a-z"],
  ["c", String.raw`\x00-\x1f\x7f`],
  ["d", "0-9"],
  ["g", String.raw`\x21-\x7e`],
  ["l", "a-z"],
  ["p", "!-/:-@\\[-`{-~"],
  ["s", String.raw`\s`],
  ["u", "a-z"],
  ["w", "a-z0-9"],
  ["x", "0-9a-f"],
]);

const REGEX_SPECIAL = new Set([
  "\\",
  "/",
  "^",
  "$",
  ".",
  "|",
  "?",
  "*",
  "+",
  "(",
  ")",
  "[",
  "]",
  "{",
  "}",
]);

const STEP_ONE = 1;
const STEP_TWO = 2;
const LAST_OFFSET = -1;

interface ScanStep {
  readonly nextIndex: number;
  readonly inBracket: boolean;
  readonly token: string;
}

function escapeRegexChar(ch: string): string {
  if (REGEX_SPECIAL.has(ch)) {
    return `\\${ch}`;
  }
  return ch;
}

function translateLuaEscape(next: string, inBracket: boolean): string {
  const lower = next.toLowerCase();
  const body = LUA_CLASSES.get(lower);
  if (body === undefined) {
    return escapeRegexChar(next);
  }
  if (inBracket) {
    // Inside `[...]`, approximate Lua classes by their character-class body.
    return body;
  }
  if (next !== lower) {
    return `[^${body}]`;
  }
  return `[${body}]`;
}

function translateHyphen(previous: string | undefined): string {
  if (previous !== undefined && previous !== "^" && previous !== "(" && previous !== "|") {
    return "*?";
  }
  return "-";
}

function stepOutsideBracket(ch: string, out: string, idx: number): ScanStep {
  if (ch === "[") {
    return { inBracket: true, nextIndex: idx + STEP_ONE, token: "[" };
  }
  if (ch === "-") {
    return {
      inBracket: false,
      nextIndex: idx + STEP_ONE,
      token: translateHyphen(out.at(LAST_OFFSET)),
    };
  }
  if (ch === "{" || ch === "}" || ch === "|" || ch === "\\") {
    return { inBracket: false, nextIndex: idx + STEP_ONE, token: `\\${ch}` };
  }
  return { inBracket: false, nextIndex: idx + STEP_ONE, token: ch };
}

function stepInsideBracket(ch: string, idx: number): ScanStep {
  if (ch === "]") {
    return { inBracket: false, nextIndex: idx + STEP_ONE, token: "]" };
  }
  if (ch === "\\") {
    return { inBracket: true, nextIndex: idx + STEP_ONE, token: String.raw`\\` };
  }
  return { inBracket: true, nextIndex: idx + STEP_ONE, token: ch };
}

interface StepInput {
  readonly pattern: string;
  readonly idx: number;
  readonly inBracket: boolean;
  readonly out: string;
}

function stepLuaPattern({ pattern, idx, inBracket, out }: StepInput): ScanStep {
  const ch = pattern[idx] ?? "";
  if (ch === "%" && idx + STEP_ONE < pattern.length) {
    const nextChar = pattern[idx + STEP_ONE] ?? "";
    return {
      inBracket,
      nextIndex: idx + STEP_TWO,
      token: translateLuaEscape(nextChar, inBracket),
    };
  }
  if (inBracket) {
    return stepInsideBracket(ch, idx);
  }
  return stepOutsideBracket(ch, out, idx);
}

/** Converts a lowercased Lua search pattern into a JavaScript `RegExp` source. */
function luaPatternToRegexSource(pattern: string): string {
  let out = "";
  let inBracket = false;
  let idx = 0;
  while (idx < pattern.length) {
    const {
      inBracket: nextBracket,
      nextIndex,
      token,
    } = stepLuaPattern({
      idx,
      inBracket,
      out,
      pattern,
    });
    out += token;
    inBracket = nextBracket;
    idx = nextIndex;
  }
  return out;
}

/**
 * Matches `text` against `query` using case-insensitive Lua pattern semantics
 * (`txt:lower():find(searchStr)`). Falls back to plain substring matching if the pattern is
 * malformed while the user is typing.
 */
function luaPatternMatch(text: string, query: string): boolean {
  const needle = query.toLowerCase();
  if (needle === "") {
    return false;
  }
  const haystack = text.toLowerCase();
  try {
    const regex = new RegExp(luaPatternToRegexSource(needle), "u");
    return regex.test(haystack);
  } catch {
    return haystack.includes(needle);
  }
}

function searchMatchAttr(label: string, search: string): "true" | undefined {
  if (luaPatternMatch(label, search)) {
    return "true";
  }
  return undefined;
}

function cardSearchAttr(label: string, search: string, isOverlay: boolean): "true" | undefined {
  if (isOverlay || search === "") {
    return undefined;
  }
  return searchMatchAttr(label, search);
}

export { cardSearchAttr, luaPatternMatch, searchMatchAttr };
