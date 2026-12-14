// Upstream Calcs section placement (`CalcsTab.lua:38,226-319,370-375`).
// Internal layout state mutates column Y cursors in place during placement.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

const COL_WIDTH = 230;
const COL_GAP = 8;
const BASE_X = 4;
const BASE_Y = 30;
const DEFAULT_VIEWPORT_WIDTH = 1200;
const DEFAULT_VIEWPORT_HEIGHT = 800;
const FIRST_COL = 1;
const SECOND_COL = 2;
const MIN_COLS = 3;
const GROUP2_COL = 4;
const GROUP3_COL = 5;
const FALLBACK_PAD = 4;
const ZERO = 0;
const ONE = 1;
const TWO = 2;

interface LayoutCardInput {
  readonly id: string;
  readonly group: number;
  /** Width in columns (1 or 3). */
  readonly width: number;
  /** Measured or estimated pixel height. */
  readonly height: number;
}

interface CardPlacement {
  readonly x: number;
  readonly y: number;
  readonly width: number;
}

interface CalcsLayoutResult {
  readonly positions: Readonly<Record<string, CardPlacement>>;
  readonly totalHeight: number;
  readonly totalWidth: number;
}

interface LayoutState {
  readonly colY: number[];
  readonly positions: Record<string, CardPlacement>;
  maxY: number;
}

/** Width in pixels of a section spanning `widthCols` columns (`width * 230 + 8 * (width - 1)`). */
function sectionWidthPx(widthCols: number): number {
  const cols = Math.max(ONE, widthCols);
  return cols * COL_WIDTH + COL_GAP * (cols - ONE);
}

/** Estimates initial card height before ResizeObserver measures the DOM. */
function estimateCardHeight(headerCount: number, rowCount: number): number {
  const HEADER_H = 22;
  const ROW_H = 20;
  const PAD = 4;
  return Math.max(HEADER_H, headerCount * HEADER_H + rowCount * ROW_H + PAD);
}

function columnY(colY: readonly number[], col: number): number {
  return colY[col] ?? BASE_Y;
}

function shortestColumnAsc(colY: readonly number[]): number {
  let bestCol = FIRST_COL;
  let minY = columnY(colY, FIRST_COL);
  for (let colIdx = SECOND_COL; colIdx <= MIN_COLS; colIdx += ONE) {
    const candidateY = columnY(colY, colIdx);
    if (candidateY < minY) {
      bestCol = colIdx;
      minY = candidateY;
    }
  }
  return bestCol;
}

function shortestColumnDesc(colY: readonly number[]): number {
  let bestCol = MIN_COLS;
  let minY = columnY(colY, MIN_COLS);
  for (let colIdx = SECOND_COL; colIdx >= FIRST_COL; colIdx -= ONE) {
    const candidateY = columnY(colY, colIdx);
    if (candidateY < minY) {
      bestCol = colIdx;
      minY = candidateY;
    }
  }
  return bestCol;
}

function placeCardInColumn(state: LayoutState, card: LayoutCardInput, col: number): void {
  const x = BASE_X + (COL_WIDTH + COL_GAP) * (col - ONE);
  const y = columnY(state.colY, col);
  const width = sectionWidthPx(card.width);
  state.positions[card.id] = { width, x, y };
  const nextY = y + card.height + COL_GAP;
  for (let colIdx = col; colIdx < col + card.width; colIdx += ONE) {
    state.colY[colIdx] = nextY;
  }
  state.maxY = Math.max(state.maxY, nextY);
}

function resolvePrimaryColumn(
  card: LayoutCardInput,
  colY: number[],
  maxCol: number,
): number | undefined {
  if (card.group === FIRST_COL) {
    if (card.width === ONE) {
      return shortestColumnAsc(colY);
    }
    colY[FIRST_COL] = Math.max(
      columnY(colY, FIRST_COL),
      columnY(colY, SECOND_COL),
      columnY(colY, MIN_COLS),
    );
    return FIRST_COL;
  }
  if (card.group === SECOND_COL && maxCol >= GROUP2_COL) {
    return GROUP2_COL;
  }
  if (card.group === MIN_COLS && maxCol >= GROUP3_COL) {
    return GROUP3_COL;
  }
  return undefined;
}

function resolveFallbackColumn(
  state: LayoutState,
  card: LayoutCardInput,
  viewportHeight: number,
): number {
  const limit = Math.max(viewportHeight, state.maxY);
  if (columnY(state.colY, MIN_COLS) + card.height + FALLBACK_PAD >= limit) {
    return shortestColumnDesc(state.colY);
  }
  return MIN_COLS;
}

function levelPrimaryColumns(colY: number[]): void {
  const leveled = Math.max(
    columnY(colY, FIRST_COL),
    columnY(colY, SECOND_COL),
    columnY(colY, MIN_COLS),
  );
  colY[FIRST_COL] = leveled;
  colY[SECOND_COL] = leveled;
  colY[MIN_COLS] = leveled;
}

function placeFallbackCards(
  state: LayoutState,
  cards: readonly LayoutCardInput[],
  bounds: { readonly maxCol: number; readonly viewportHeight: number },
): void {
  levelPrimaryColumns(state.colY);
  for (const card of cards) {
    const alreadyPlaced = state.positions[card.id] !== undefined;
    const isFallbackGroup =
      card.group === MIN_COLS || (card.group === SECOND_COL && bounds.maxCol < GROUP2_COL);
    if (!alreadyPlaced && isFallbackGroup) {
      placeCardInColumn(state, card, resolveFallbackColumn(state, card, bounds.viewportHeight));
    }
  }
}

function computeMaxCols(rawViewportWidth: number, rawViewportHeight: number): number {
  let viewportWidth = DEFAULT_VIEWPORT_WIDTH;
  if (rawViewportWidth > ZERO) {
    viewportWidth = rawViewportWidth;
  }
  let viewportHeight = DEFAULT_VIEWPORT_HEIGHT;
  if (rawViewportHeight > ZERO) {
    viewportHeight = rawViewportHeight;
  }
  const portrait =
    rawViewportWidth > ZERO && rawViewportHeight > ZERO && viewportWidth < viewportHeight;
  if (portrait) {
    return MIN_COLS;
  }
  return Math.max(MIN_COLS, Math.floor(viewportWidth / (COL_WIDTH + COL_GAP)));
}

/**
 * Places Calcs sections into 230px columns with 8px gaps matching upstream `CalcsTab:Draw`:
 * - Group 1 takes columns 1-3 (narrow cards go to the shortest column; 3-wide starts below all 3).
 * - Group 2 stacks in column 4 when `maxCol >= 4` and not portrait.
 * - Group 3 stacks in column 5 when `maxCol >= 5` and not portrait.
 * - Fallback when `maxCol < 5` levels columns 1-3 and places group 3 (plus group 2 in portrait or
 *   when `maxCol < 4`) starting in column 3, spilling to shortest of columns 3..1.
 */
function effectiveViewportHeight(rawViewportHeight: number): number {
  if (rawViewportHeight > ZERO) {
    return rawViewportHeight;
  }
  return DEFAULT_VIEWPORT_HEIGHT;
}

function placePrimaryCards(
  state: LayoutState,
  cards: readonly LayoutCardInput[],
  maxCol: number,
): void {
  for (const card of cards) {
    const col = resolvePrimaryColumn(card, state.colY, maxCol);
    if (col !== undefined) {
      placeCardInColumn(state, card, col);
    }
  }
}

function layoutCalcCards(
  cards: readonly LayoutCardInput[],
  rawViewportWidth: number,
  rawViewportHeight: number,
): CalcsLayoutResult {
  const maxCol = computeMaxCols(rawViewportWidth, rawViewportHeight);
  const state: LayoutState = { colY: [], maxY: BASE_Y, positions: {} };
  placePrimaryCards(state, cards, maxCol);
  if (maxCol < GROUP3_COL) {
    placeFallbackCards(state, cards, {
      maxCol,
      viewportHeight: effectiveViewportHeight(rawViewportHeight),
    });
  }
  return {
    positions: state.positions,
    totalHeight: state.maxY + FALLBACK_PAD,
    totalWidth: BASE_X * TWO + sectionWidthPx(Math.min(maxCol, GROUP3_COL)),
  };
}

export { estimateCardHeight, layoutCalcCards, sectionWidthPx };
export type { CardPlacement, LayoutCardInput };
