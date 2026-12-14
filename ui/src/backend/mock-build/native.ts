// Mock implementations of native picker, build-file, codec, and saved-build compare commands.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import { BASE_STATS, GAME_STATS, demoBuild, demoTree, mockConfigOptions } from "../mock-demo";
import type {
  BuildFileCommands,
  BuildView,
  CompareCommands,
  ExportedBuild,
  Game,
  GameAssetManifest,
  GemRankingResult,
  IpcClient,
  RankGemsInput,
} from "../types";
import { attachSetSnapshots, copySetSnapshots, getSetSnapshots, parseSetSnapshots } from "./sets";
import {
  createBuildFileMockCommands,
  evaluateSaved,
  evaluateToCompare,
} from "../build-files/mock-commands";
import { mockBaseItems, mockRares, mockUniques, mockViscera } from "./base-items";
import { mockGemRanking, mockGems } from "./gems";
import type { BuildFileMockContext } from "../build-files/mock-commands";
import type { SetSnapshots } from "./sets";
import { createMockCompare } from "../build-files/mock-compare";
import { mockRunes } from "./item-controls";
import { parseBuildView } from "../validate/build-view";
import { recalculate } from "../mock-stats";

const MOCK_PAYLOAD_PREFIX = "<!--pobrs-mock:";
const MOCK_PAYLOAD_PATTERN = /<!--pobrs-mock:(?<data>[A-Za-z0-9+/=]+)-->/u;
const MINIMUM_SHARE_CODE_LENGTH = 16;
const VALID_BASE64URL = /^[A-Za-z0-9+/_=-]+$/u;
// Build files on disk start with an optional `<?xml ...?>` prolog.
const ROOT_TAG_PATTERN = /^(?:<\?xml[^>]*\?>\s*)?<(?<root>PathOfBuilding2?)(?:\s|\/?>)/u;
const NON_ASCII = /[^\u0020-\u007E\t\n\r]/gu;
const utf8Encoder = new TextEncoder();
const utf8Decoder = new TextDecoder();

interface MockExportPayload {
  readonly build: BuildView;
  readonly sets: SetSnapshots;
}

function encodeUtf8Base64(text: string): string {
  let binary = "";
  for (const byte of utf8Encoder.encode(text)) {
    binary += String.fromCodePoint(byte);
  }
  return btoa(binary);
}

function decodeUtf8Base64(encoded: string): string {
  const binary = atob(encoded);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.codePointAt(index) ?? 0;
  }
  return utf8Decoder.decode(bytes);
}

function escapeXml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll(NON_ASCII, (char) => `&#x${(char.codePointAt(0) ?? 0).toString(16)};`);
}

/**
 * Stand-in for the XML and share code that the desktop backend writes. It embeds the edited
 * mock build and inactive set snapshots as a JSON payload so re-importing preserves edits. This
 * is not the real codec: the Rust `pob-app` share code tests are the codec authority.
 */
function exportOf(build: BuildView): ExportedBuild {
  const root = build.game === "poe2" ? "PathOfBuilding2" : "PathOfBuilding";
  const payload: MockExportPayload = {
    build: { ...build, active_build_name: null, can_redo: false, can_undo: false, is_dirty: false },
    sets: getSetSnapshots(build),
  };
  const encodedPayload = encodeUtf8Base64(JSON.stringify(payload));
  const banditAttr = build.bandit === null ? "" : ` bandit="${escapeXml(build.bandit)}"`;
  const xml =
    `<${root}><Build level="${build.level}" className="${escapeXml(build.class_name ?? "")}"${banditAttr}/>` +
    `<Tree activeSpec="${build.active_spec}"><Spec nodes="${build.allocated_nodes.join(",")}"/></Tree>` +
    `<Notes>${escapeXml(build.notes)}</Notes>` +
    `${MOCK_PAYLOAD_PREFIX}${encodedPayload}--></${root}>`;
  return { share_code: btoa(xml).replaceAll("+", "-").replaceAll("/", "_"), xml };
}

function decodeShareCodeXml(text: string): string {
  if (text.length < MINIMUM_SHARE_CODE_LENGTH || !VALID_BASE64URL.test(text)) {
    throw new Error("input is not build XML or a share code");
  }
  let decoded = "";
  try {
    decoded = atob(text.replaceAll("-", "+").replaceAll("_", "/"));
  } catch {
    throw new Error("invalid share code");
  }
  // The mock does not inflate real deflate-compressed share codes; they fail this check.
  if (!ROOT_TAG_PATTERN.test(decoded)) {
    throw new Error("invalid share code");
  }
  return decoded;
}

function parsePayloadJson(encoded: string): MockExportPayload {
  const parsed: unknown = JSON.parse(decodeUtf8Base64(encoded));
  if (
    typeof parsed !== "object" ||
    parsed === null ||
    !("build" in parsed) ||
    !("sets" in parsed)
  ) {
    throw new Error("invalid build XML payload");
  }
  const build = parseBuildView(parsed.build, "import_build");
  return { build, sets: parseSetSnapshots(parsed.sets, build) };
}

function parseEmbeddedPayload(xml: string): MockExportPayload | undefined {
  if (!xml.includes(MOCK_PAYLOAD_PREFIX)) {
    return undefined;
  }
  const encoded = MOCK_PAYLOAD_PATTERN.exec(xml)?.groups?.["data"];
  if (encoded === undefined) {
    throw new Error("invalid build XML payload");
  }
  try {
    return parsePayloadJson(encoded);
  } catch {
    throw new Error("invalid build XML payload");
  }
}

function restorePayload(payload: MockExportPayload, evaluated: boolean): BuildView {
  const { game } = payload.build;
  const restored = attachSetSnapshots(
    {
      ...payload.build,
      evaluated,
      flags: evaluated ? payload.build.flags : {},
      non_finite_stats: evaluated ? payload.build.non_finite_stats : {},
      stats: evaluated ? payload.build.stats : {},
      strings: evaluated ? payload.build.strings : {},
    },
    payload.sets,
  );
  if (!evaluated) {
    return restored;
  }
  const baseStats = { ...BASE_STATS, ...GAME_STATS[game] };
  return copySetSnapshots(restored, recalculate(restored, baseStats, demoTree(game)));
}

/**
 * Parses build XML or a mock share code into its restored build view. When the XML embeds a mock
 * payload, the payload wins and the visible XML attributes and `<Notes>` are ignored. Other valid
 * XML selects the demo build of the root tag's game.
 */
function importMockBuild(input: string, loaded: ReadonlySet<Game>): BuildView {
  const text = input.trim();
  const xml = text.startsWith("<") ? text : decodeShareCodeXml(text);
  const root = ROOT_TAG_PATTERN.exec(xml)?.groups?.["root"];
  if (root === undefined || !xml.endsWith(">")) {
    throw new Error("invalid build XML");
  }
  const payload = parseEmbeddedPayload(xml);
  const game: Game = payload?.build.game ?? (root === "PathOfBuilding2" ? "poe2" : "poe1");
  const evaluated = loaded.has(game);
  return payload === undefined ? demoBuild(game, evaluated) : restorePayload(payload, evaluated);
}

type NativeMockCommands = Pick<
  IpcClient,
  | keyof BuildFileCommands
  | keyof CompareCommands
  | "getGameAssetManifest"
  | "listBaseItems"
  | "listConfigOptions"
  | "listGems"
  | "listRunes"
  | "listRares"
  | "listUniques"
  | "listViscera"
  | "rankGems"
>;

interface NativeMockContext extends BuildFileMockContext {
  readonly activeGame: () => Game;
  /** Recalculates `edited`, an edit of `current`. */
  readonly recalculate: (current: BuildView, edited: BuildView) => BuildView;
  /** Registers what a new active build removes: the compared builds. */
  readonly onBuildReplaced: (clear: () => void) => void;
}

function rankGems(context: NativeMockContext, input: RankGemsInput): GemRankingResult {
  const build = context.requireBuild();
  if (!context.loaded.has(build.game)) {
    throw new Error(`no game data loaded for ${build.game}`);
  }
  return mockGemRanking(build, input);
}

/** The list of a game, or an empty list when its data is not loaded. */
function listLoaded<TItem>(
  context: NativeMockContext,
  game: Game,
  list: (game: Game) => readonly TItem[],
): readonly TItem[] {
  return context.loaded.has(game) ? list(game) : [];
}

const NO_ASSET_MANIFEST: GameAssetManifest | undefined = undefined;

function createNativeMockCommands(context: NativeMockContext): NativeMockCommands {
  const { clear, ...compare } = createMockCompare({
    edit: context.edit,
    evaluateInput: (input) =>
      evaluateToCompare(context, "The imported comparison", importMockBuild(input, context.loaded)),
    evaluateSaved: (name) => evaluateSaved(context, name),
    loaded: context.loaded,
    recalculate: context.recalculate,
    requireBuild: context.requireBuild,
  });
  context.onBuildReplaced(clear);
  return {
    ...createBuildFileMockCommands(context),
    ...compare,
    getGameAssetManifest: async () => NO_ASSET_MANIFEST,
    listBaseItems: async (game: Game) => listLoaded(context, game, mockBaseItems),
    listConfigOptions: async (game: Game) => listLoaded(context, game, mockConfigOptions),
    listGems: async (game: Game) => listLoaded(context, game, mockGems),
    listRares: async (game: Game) => listLoaded(context, game, mockRares),
    listRunes: async (game: Game) => listLoaded(context, game, mockRunes),
    listUniques: async (game: Game) => listLoaded(context, game, mockUniques),
    listViscera: async (game: Game) => listLoaded(context, game, mockViscera),
    rankGems: async (input: RankGemsInput) => rankGems(context, input),
  };
}

export { createNativeMockCommands, exportOf, importMockBuild };
