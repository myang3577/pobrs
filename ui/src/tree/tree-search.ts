// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { CLUSTER_NODE_ID_MIN } from "./draw/jewel-radius";
import type { TimelessNodeAnnotation } from "../backend/tree-annotations";
import type { TreeNodeView } from "../backend/types";

/** Node state outside the tree data that some filters read. */
interface SearchContext {
  /** Allocated node IDs, for `is:allocated` and `is:unallocated`. */
  readonly allocated?: ReadonlySet<number> | undefined;
  /** Timeless jewel changes by node ID. Their names and stats are searchable. */
  readonly timeless?: ReadonlyMap<number, TimelessNodeAnnotation> | undefined;
  /** Mounted cluster jewel child sockets with static tree IDs, for `is:cluster`. */
  readonly clusterSockets?: ReadonlySet<number> | undefined;
}

/** The searchable lines of one node, in lower case. */
interface Subject {
  readonly node: TreeNodeView;
  readonly allocated: boolean;
  /** Whether the node is a cluster jewel node or a mounted cluster child socket. */
  readonly cluster: boolean;
  readonly names: readonly string[];
  readonly stats: readonly string[];
}

type SubjectTest = (subject: Subject) => boolean;
type LineTest = (line: string) => boolean;

/** One search word. A negated term matches the nodes that its test rejects. */
interface Term {
  readonly negate: boolean;
  readonly test: SubjectTest;
}

/**
 * Commas, then regex words that can hold spaces and commas, then plain words. A regex word ends
 * at its closing `/` and optional flags, before a space, a comma, or the end, so `/a/b` stays one
 * plain word.
 */
const TOKEN = /,|[-!]?(?:[a-z]+:)?\/(?:\\.|[^\\/])+\/[gimsu]*(?=$|[\s,])|[^\s,]+/giu;
const REGEX_LITERAL = /^\/(?<pattern>.+)\/(?<flags>[gimsu]*)$/isu;
/** Longest regex pattern. A longer one matches as text, which limits slow backtracking. */
const MAX_PATTERN_LENGTH = 128;
const FIELD_PREFIX = /^(?<field>is|name|stat):(?<value>.*)$/isu;
/** A leading `-` or `!` negates a word that has more after it. */
const NEGATION = /^[-!](?=.)/su;

const FLAGS: ReadonlyMap<string, SubjectTest> = new Map<string, SubjectTest>([
  ["allocated", (subject) => subject.allocated],
  ["cluster", (subject) => subject.cluster],
  ["keystone", (subject) => subject.node.kind === "keystone"],
  ["mastery", (subject) => subject.node.kind === "mastery"],
  ["notable", (subject) => subject.node.kind === "notable"],
  ["small", (subject) => subject.node.kind === "normal"],
  ["socket", (subject) => subject.node.kind === "socket"],
  ["unallocated", (subject) => !subject.allocated],
]);

function literalTest(text: string): LineTest {
  const needle = text.toLowerCase();
  return (line) => line.includes(needle);
}

/**
 * The compiled user regex, or `undefined` when it is not valid. Search always ignores case, and
 * `g` is dropped because it makes `test` stateful. A pattern that Unicode rules reject, such as
 * `\d+\%`, compiles without them.
 */
function compileRegex(pattern: string, flags: string): RegExp | undefined {
  const extra = [...new Set(flags)].filter((flag) => flag === "m" || flag === "s").join("");
  for (const unicode of ["u", ""]) {
    try {
      return new RegExp(pattern, `i${extra}${unicode}`);
    } catch {
      // Try the next flag set.
    }
  }
  return undefined;
}

/** A `/pattern/flags` regex that ignores case, or a literal match when it is invalid or long. */
function lineTest(value: string): LineTest {
  const { pattern, flags = "" } = REGEX_LITERAL.exec(value)?.groups ?? {};
  if (pattern === undefined) {
    return literalTest(value);
  }
  if (pattern.length > MAX_PATTERN_LENGTH) {
    return literalTest(pattern);
  }
  const regex = compileRegex(pattern, flags);
  if (regex === undefined) {
    return literalTest(pattern);
  }
  return (line) => regex.test(line);
}

/** A test that any name or stat line passes. */
function anyLine(test: LineTest): SubjectTest {
  return (subject) => subject.names.some(test) || subject.stats.some(test);
}

/** The test of `field:value`. `undefined` for a prefix without a value. */
function fieldTest(field: string, value: string, word: string): SubjectTest | undefined {
  if (value === "") {
    return undefined;
  }
  const kind = field.toLowerCase();
  if (kind === "is") {
    // An unknown flag matches its text, like a plain word.
    return FLAGS.get(value.toLowerCase()) ?? anyLine(literalTest(word));
  }
  const test = lineTest(value);
  if (kind === "name") {
    return (subject) => subject.names.some(test);
  }
  return (subject) => subject.stats.some(test);
}

/** The test of a word without its negation. `undefined` for a prefix without a value. */
function wordTest(word: string): SubjectTest | undefined {
  const { field, value } = FIELD_PREFIX.exec(word)?.groups ?? {};
  if (field === undefined || value === undefined) {
    return anyLine(lineTest(word));
  }
  return fieldTest(field, value, word);
}

function parseTerm(word: string): Term | undefined {
  const body = word.replace(NEGATION, "");
  const test = wordTest(body);
  if (test === undefined) {
    return undefined;
  }
  return { negate: body !== word, test };
}

/** Alternatives of a query. Commas separate them. Terms of one alternative must all match. */
function parseQuery(query: string): Term[][] {
  const alternatives: Term[][] = [[]];
  for (const [token] of query.matchAll(TOKEN)) {
    if (token === ",") {
      alternatives.push([]);
    } else {
      const term = parseTerm(token);
      if (term !== undefined) {
        alternatives.at(-1)?.push(term);
      }
    }
  }
  return alternatives.filter((terms) => terms.length > 0);
}

function lower(lines: readonly string[]): string[] {
  return lines.map((line) => line.toLowerCase());
}

/** The tree data stats of a node. Stats that a timeless jewel replaced no longer exist. */
function treeStats(
  node: TreeNodeView,
  timeless: TimelessNodeAnnotation | undefined,
): readonly string[] {
  if (timeless?.replaced === true) {
    return [];
  }
  return node.stats;
}

function subjectOf(node: TreeNodeView, context: SearchContext): Subject {
  const timeless = context.timeless?.get(node.id);
  const names = [node.name];
  if (timeless !== undefined) {
    names.push(timeless.display_name);
  }
  const masteryStats = node.mastery_effects.flatMap((effect) => effect.stats);
  return {
    allocated: context.allocated?.has(node.id) ?? false,
    cluster: node.id >= CLUSTER_NODE_ID_MIN || (context.clusterSockets?.has(node.id) ?? false),
    names: lower(names),
    node,
    stats: lower([...treeStats(node, timeless), ...masteryStats, ...(timeless?.stats ?? [])]),
  };
}

/**
 * The nodes that match every term of at least one comma-separated alternative, in node order.
 * Text matching ignores case. A term is a word that the name, stat, mastery effect, or timeless
 * jewel lines contain; a `/pattern/` regex with optional flags (invalid ones match as text);
 * `name:word` or `stat:word` for one field; `is:notable`, `is:keystone`, `is:mastery`,
 * `is:socket`, `is:small`, `is:cluster`, `is:allocated`, or `is:unallocated`; or any of these
 * after `-` or `!`, which matches the nodes that the term rejects.
 */
function findMatchingNodes(
  nodes: readonly TreeNodeView[],
  query: string,
  context: SearchContext = {},
): TreeNodeView[] {
  const alternatives = parseQuery(query);
  if (alternatives.length === 0) {
    return [];
  }
  return nodes.filter((node) => {
    const subject = subjectOf(node, context);
    return alternatives.some((terms) => terms.every((term) => term.test(subject) !== term.negate));
  });
}

export { findMatchingNodes };
export type { SearchContext };
