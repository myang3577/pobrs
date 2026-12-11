// Mock implementations of native picker, build-file, codec, and saved-build compare commands.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import { BASE_STATS, GAME_STATS, demoBuild, demoTree, mockConfigOptions } from "../mock-demo";
import type {
  BuildImportSummary,
  BuildView,
  ExportedBuild,
  Game,
  GameAssetManifest,
  IpcClient,
  PickRequest,
  RankSupportGemsInput,
  SupportRankingResult,
} from "../types";
import {
  attachSetSnapshots,
  copySetSnapshots,
  diffBuilds,
  getSetSnapshots,
  parseSetSnapshots,
} from "./sets";
import { mockBaseItems, mockUniques } from "./base-items";
import { mockGems, mockSupportRanking } from "./gems";
import { GAME_LABELS } from "../../shared/game-labels";
import type { MockHistory } from "../mock-saved";
import type { SetSnapshots } from "./sets";
import { mockRunes } from "./item-controls";
import { parseBuildView } from "../validate/build-view";
import { recalculate } from "../mock-stats";
import { savedBuild } from "../mock-saved";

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
  | "compareSavedBuild"
  | "evaluateSavedBuild"
  | "exportBuildFile"
  | "getGameAssetManifest"
  | "importBuildFile"
  | "listBaseItems"
  | "listConfigOptions"
  | "listGems"
  | "listRunes"
  | "listUniques"
  | "pickPath"
  | "rankSupportGems"
>;

interface NativeMockContext {
  /** The game of the active build, or the active game when no build is imported. */
  readonly activeGame: () => Game;
  readonly history: MockHistory;
  readonly loaded: ReadonlySet<Game>;
  readonly requireBuild: () => BuildView;
  readonly importBuild: (input: string) => BuildImportSummary;
}

function mockPickPath(request: PickRequest): string {
  if (request.kind === "directory") {
    return request.title.includes("PoE 2") ? "/mock/poe2-data" : "/mock/poe1-data";
  }
  if (request.kind === "open-xml") {
    return "/mock/build.xml";
  }
  return "/mock/export.xml";
}

function evaluateSaved(context: NativeMockContext, name: string): BuildView {
  const saved = savedBuild(context.history, name);
  if (saved.game !== context.activeGame()) {
    throw new Error(`${name} is a ${GAME_LABELS[saved.game]} build. Switch game to compare.`);
  }
  if (!context.loaded.has(saved.game)) {
    throw new Error(`load ${GAME_LABELS[saved.game]} game data to compare`);
  }
  const evaluated = saved.evaluated
    ? saved
    : recalculate(
        { ...saved, evaluated: true },
        { ...BASE_STATS, ...GAME_STATS[saved.game] },
        demoTree(saved.game),
      );
  return {
    ...evaluated,
    active_build_name: null,
    can_redo: false,
    can_undo: false,
    is_dirty: false,
  };
}

function rankSupports(
  context: NativeMockContext,
  input: RankSupportGemsInput,
): SupportRankingResult {
  const build = context.requireBuild();
  if (!context.loaded.has(build.game)) {
    throw new Error(`no game data loaded for ${build.game}`);
  }
  return mockSupportRanking(build, input);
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
  return {
    compareSavedBuild: async (name: string) => {
      const active = context.requireBuild();
      return diffBuilds(active, evaluateSaved(context, name));
    },
    evaluateSavedBuild: async (name: string) => evaluateSaved(context, name),
    exportBuildFile: async (path: string) => {
      context.requireBuild();
      if (path.trim() === "") {
        throw new Error("export path is empty");
      }
    },
    getGameAssetManifest: async () => NO_ASSET_MANIFEST,
    importBuildFile: async (path: string) => {
      if (path.trim() === "") {
        throw new Error("import path is empty");
      }
      const xml = path.toLowerCase().includes("poe2") ? "<PathOfBuilding2/>" : "<PathOfBuilding/>";
      return context.importBuild(xml);
    },
    listBaseItems: async (game: Game) => listLoaded(context, game, mockBaseItems),
    listConfigOptions: async (game: Game) => listLoaded(context, game, mockConfigOptions),
    listGems: async (game: Game) => listLoaded(context, game, mockGems),
    listRunes: async (game: Game) => listLoaded(context, game, mockRunes),
    listUniques: async (game: Game) => listLoaded(context, game, mockUniques),
    pickPath: async (request: PickRequest) => mockPickPath(request),
    rankSupportGems: async (input: RankSupportGemsInput) => rankSupports(context, input),
  };
}

export { createNativeMockCommands, exportOf, importMockBuild };
