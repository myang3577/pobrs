// Tree positions, scales, and sprite sizes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// A scene test checks each draw call of the scene.
/* oxlint-disable eslint/max-statements, vitest/max-expects */

// Scenes and canvases are mutable test values that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, GameAssetManifest, TreeGraphView, TreeNodeView } from "../../backend/types";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { loadedSprites, manifestOf, poe1Sprites, poe2Sprites, treeNode } from "./sprite-fixtures";
import type { DrawState } from "../../tree/draw/scene/tree-draw";
import type { RecordingCanvas } from "./recording-canvas";
import type { TreeSprites } from "./sprite-art";
import { drawTree } from "../../tree/draw/scene/tree-draw";
import { recordingCanvas } from "./recording-canvas";

const SIZE = { height: 600, width: 800 };
const ICON = "Art/2DArt/SkillIcons/passives/2handeddamage.png";

class FakePath2D {
  moveTo = (): void => undefined;
  lineTo = (): void => undefined;
  arc = (): void => undefined;
}

beforeEach(() => {
  vi.stubGlobal("Path2D", FakePath2D);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

interface Scene {
  readonly nodes: readonly TreeNodeView[];
  readonly graph?: Partial<TreeGraphView>;
  readonly allocated?: readonly number[];
  readonly hoverId?: number | undefined;
  readonly className?: string | null | undefined;
  readonly ascendancyName?: string | null | undefined;
  readonly sprites?: TreeSprites | undefined;
  readonly scale?: number;
  readonly game?: Game;
  readonly jewelRadii?: DrawState["jewelRadii"];
}

function draw(scene: Scene): RecordingCanvas {
  const canvas = recordingCanvas();
  const graph: TreeGraphView = { edges: [], nodes: scene.nodes, version: "t", ...scene.graph };
  drawTree(canvas.context, {
    allocated: new Set(scene.allocated),
    ascendancyName: scene.ascendancyName,
    className: scene.className,
    clusterSockets: new Set(),
    game: scene.game ?? "poe1",
    graph,
    hoverId: scene.hoverId,
    jewelRadii: scene.jewelRadii ?? new Map(),
    matches: new Set(),
    nodeById: new Map(scene.nodes.map((node) => [node.id, node])),
    path: new Set(),
    pathStart: undefined,
    size: SIZE,
    sprites: scene.sprites,
    view: { offsetX: 400, offsetY: 300, scale: scene.scale ?? 0.5 },
  });
  return canvas;
}

function sheetsOf(canvas: RecordingCanvas): readonly string[] {
  return canvas.images.map((call) => call.src);
}

const POE1 = manifestOf("poe1", poe1Sprites());

describe("sprite nodes", () => {
  it("draws the icon clipped to a circle, then the frame", () => {
    const node = treeNode(1, { icon: ICON });
    const canvas = draw({ allocated: [1], nodes: [node], sprites: loadedSprites(POE1) });
    expect(sheetsOf(canvas)).toStrictEqual(["tree/skills-3.jpg", "tree/frame-3.png"]);
    expect(canvas.clips).toHaveLength(1);
    const [icon, frame] = canvas.images;
    // 26 sprite pixels are 26 * 2.66 tree units, drawn at scale 0.5 around the canvas center.
    expect(icon?.dw).toBeCloseTo(26 * 2.66 * 0.5);
    expect(frame?.dw).toBeCloseTo(39 * 2.66 * 0.5);
    expect(frame?.dx).toBeCloseTo(400 - (39 * 2.66 * 0.5) / 2);
  });

  it("draws plain shapes without a manifest", () => {
    const canvas = draw({ nodes: [treeNode(1, { icon: ICON })], sprites: undefined });
    expect(canvas.images).toHaveLength(0);
  });

  it("draws node sprites at wide full-tree zoom scales", () => {
    const node = treeNode(1, { icon: ICON });
    const sprites = loadedSprites(POE1);
    const overview = draw({ nodes: [node], scale: 0.03, sprites });
    expect(sheetsOf(overview)).toContain("tree/skills-disabled-3.jpg");
    expect(sheetsOf(overview)).toContain("tree/frame-3.png");
  });

  it("draws the plain node while a sheet of its art still loads", () => {
    const sprites = loadedSprites(POE1, new Set(["tree/frame-3.png"]));
    const canvas = draw({ nodes: [treeNode(1, { icon: ICON })], sprites });
    expect(canvas.images).toHaveLength(0);
  });

  it("skips nodes off the canvas", () => {
    const node = treeNode(1, { icon: ICON, x: 50_000 });
    const canvas = draw({ nodes: [node], sprites: loadedSprites(POE1) });
    expect(canvas.images).toHaveLength(0);
  });

  it("draws the effect of an allocated mastery before the nodes", () => {
    const mastery = treeNode(2, {
      active_effect_image: "Art/Effect.png",
      active_icon: "Art/Active.png",
      granted_skills: [],
      kind: "mastery",
      mastery_effects: [{ id: 1, stats: [], unsupported_lines: [] }],
      unsupported_lines: [],
    });
    const canvas = draw({
      allocated: [2],
      nodes: [treeNode(1, { icon: ICON, x: 10 }), mastery],
      sprites: loadedSprites(POE1),
    });
    expect(sheetsOf(canvas)[0]).toBe("tree/mastery-active-effect-3.png");
    expect(sheetsOf(canvas)).toContain("tree/mastery-active-selected-3.png");
  });

  it("fills a dark disc inside iconless skill frames so cluster small passives do not look hollow", () => {
    const clusterSmall = treeNode(3, { kind: "normal" });
    const canvas = draw({ allocated: [3], nodes: [clusterSmall], sprites: loadedSprites(POE1) });
    expect(sheetsOf(canvas)).toStrictEqual(["tree/frame-3.png"]);
    expect(canvas.fills).toContain("#161a22");
  });

  it("omits fallback geometric dot for hidden PoE 2 class start nodes", () => {
    const manifest: GameAssetManifest = manifestOf("poe2", poe2Sprites());
    const classStart = treeNode(1, { kind: "start", name: "SIX" });
    const canvas = draw({
      allocated: [1],
      game: "poe2",
      nodes: [classStart],
      sprites: loadedSprites(manifest),
    });
    expect(canvas.images).toHaveLength(0);
    expect(canvas.fills).toHaveLength(0);
  });
});

describe("tree backgrounds", () => {
  it("tiles the background and mirrors half group backgrounds below the group", () => {
    const graph = {
      group_backgrounds: [
        { image: "PSGroupBackground3", is_half_image: true, x: 0, y: 0 },
        { image: "PSGroupBackground1", is_half_image: false, x: 100, y: 0 },
      ],
    };
    const canvas = draw({ graph, nodes: [], sprites: loadedSprites(POE1) });
    expect(canvas.patterns).toStrictEqual(["tree/background-3.png"]);
    const halves = canvas.images.filter((call) => call.sw === 283);
    expect(halves).toHaveLength(2);
    const [top, bottom] = halves;
    const height = 143 * 2.66 * 0.5;
    expect(top?.dy).toBeCloseTo(300 - height);
    expect(top?.flipY).toBe(1);
    expect(bottom?.flipY).toBe(-1);
    expect(bottom?.dh).toBeCloseTo(height);
    expect(canvas.images.filter((call) => call.sw === 138)).toHaveLength(1);
  });

  it("culls group backgrounds off the canvas", () => {
    const graph = {
      group_backgrounds: [{ image: "PSGroupBackground1", is_half_image: false, x: 90_000, y: 0 }],
    };
    const canvas = draw({ graph, nodes: [], sprites: loadedSprites(POE1) });
    expect(canvas.images.filter((call) => call.sw === 138)).toHaveLength(0);
  });

  it("draws the art of each PoE 1 ascendancy and the illustration of the class", () => {
    const nodes = [
      treeNode(1, { ascendancy_name: "Slayer", kind: "start" }),
      treeNode(2, { kind: "start", name: "MARAUDER" }),
    ];
    const canvas = draw({ allocated: [2], nodes, scale: 0.04, sprites: loadedSprites(POE1) });
    expect(canvas.images.some((call) => call.sw === 498)).toBe(true);
    expect(sheetsOf(canvas)).toContain("ui/tree/BackgroundStr.png");
  });

  it("draws the PoE 2 class art, the tree wheel, and one ascendancy per place", () => {
    const manifest: GameAssetManifest = manifestOf("poe2", poe2Sprites());
    const background = { class_name: "Ranger", height: 1500, width: 1500, x: 0, y: 0 };
    const graph = {
      class_backgrounds: [
        { ...background, image: "classRanger:Class0" },
        { ...background, ascendancy_name: "Pathfinder", image: "classRanger:Class3", x: 900 },
        { ...background, ascendancy_name: "Deadeye", image: "classRanger:Class3", x: 900 },
      ],
    };
    const nodes = [treeNode(1, { ascendancy_name: "Pathfinder", kind: "normal" })];
    const canvas = draw({
      allocated: [1],
      game: "poe2",
      graph,
      nodes,
      scale: 0.1,
      sprites: loadedSprites(manifest),
    });
    const art = canvas.images
      .filter((call) => call.src.includes("background"))
      .map((call) => [call.src, call.sx]);
    // The Pathfinder art is the center art and the art of its place.
    expect(art).toStrictEqual([
      ["tree/background-ranger.webp", 1500],
      ["tree/group-background.webp", 0],
      ["tree/background-ranger.webp", 1500],
    ]);
    const [classArt] = canvas.images;
    expect(classArt?.dw).toBeCloseTo(3000 * 0.1);
  });

  it("matches unascended PoE 2 Monk and Warrior class backgrounds directly by className", () => {
    const manifest: GameAssetManifest = manifestOf("poe2", poe2Sprites());
    const base = { height: 1500, width: 1500, x: 0, y: 0 };
    const graph = {
      class_backgrounds: [
        { ...base, class_name: "Monk", image: "classMonk:Class0" },
        { ...base, class_name: "Warrior", image: "classWarrior:Class0" },
      ],
    };
    const monkCanvas = draw({
      allocated: [1],
      className: "Monk",
      game: "poe2",
      graph,
      nodes: [treeNode(1, { kind: "start", name: "SIX" })],
      scale: 0.1,
      sprites: loadedSprites(manifest),
    });
    expect(sheetsOf(monkCanvas)).toStrictEqual([
      "tree/background-monk.webp",
      "tree/group-background.webp",
    ]);

    const warriorCanvas = draw({
      allocated: [2],
      className: "Warrior",
      game: "poe2",
      graph,
      nodes: [treeNode(2, { kind: "start", name: "MARAUDER" })],
      scale: 0.1,
      sprites: loadedSprites(manifest),
    });
    expect(sheetsOf(warriorCanvas)).toStrictEqual([
      "tree/background-warrior.webp",
      "tree/group-background.webp",
    ]);
  });

  it("prefers standalone ui_icons Background2 over tree_sprites.background when present", () => {
    const withUiBg: GameAssetManifest = {
      ...POE1,
      ui_icons: { ...POE1.ui_icons, Background2: "ui/tree/Background2.png" },
    };
    const canvas = draw({ nodes: [], sprites: loadedSprites(withUiBg) });
    expect(canvas.patterns).toStrictEqual(["ui/tree/Background2.png"]);
  });
});

describe("jewel ring art", () => {
  it("draws the shaded ring art of a socketed jewel and skips hovered empty sockets", () => {
    const socket = treeNode(1, { kind: "socket" });
    const canvas = draw({
      jewelRadii: new Map([[1, { increased: false, inner: 400, outer: 800 }]]),
      nodes: [socket],
      sprites: loadedSprites(POE1),
    });
    const sheets = sheetsOf(canvas);
    expect(sheets).toContain("ui/ShadedOuterRing.png");
    expect(sheets).toContain("ui/ShadedInnerRing.png");
    const outer = canvas.images.find((call) => call.src === "ui/ShadedOuterRing.png");
    expect(outer?.dw).toBeCloseTo(800 * 0.5 * 2);

    const hoveredEmpty = draw({
      hoverId: 1,
      nodes: [socket],
      sprites: loadedSprites(POE1),
    });
    expect(sheetsOf(hoveredEmpty)).not.toContain("ui/ShadedOuterRing.png");
  });
});
