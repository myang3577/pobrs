// The projection constants are upstream's camera (`Main.lua` `main:WorldToScreen`).
/* oxlint-disable eslint/no-magic-numbers */

/** Width of upstream's picture of an area: a 1920 by 1080 screen at a quarter of its size. */
const RADIUS_PICTURE_WIDTH = 480;
const RADIUS_PICTURE_HEIGHT = 270;

const COS_45 = Math.cos(Math.PI / 4);
const COS_35 = Math.cos(Math.PI * 0.195);
const SIN_35 = Math.sin(Math.PI * 0.195);

/** The point on the screen of a point on the ground, in the game's camera. */
function worldToScreen(x: number, y: number): readonly [number, number] {
  const cx = (x - y) * COS_45;
  const cy = -5.33 - (y + x) * COS_45 * COS_35;
  const cz = 122 + (y + x) * COS_45 * SIN_35;
  const width = RADIUS_PICTURE_WIDTH;
  const height = RADIUS_PICTURE_HEIGHT;
  return [
    Math.round(width * 0.5 + (cx / cz) * 1.27 * height),
    Math.round(height * 0.5 + (cy / cz) * 1.27 * height),
  ];
}

/** The outline on the screen of a circle around the character (`main:RenderCircle`). */
function circleOutline(radius: number): readonly (readonly [number, number])[] {
  const points: (readonly [number, number])[] = [];
  for (let degrees = 0; degrees < 360; degrees += 1) {
    const angle = (degrees / 180) * Math.PI;
    points.push(worldToScreen(Math.sin(angle) * radius, Math.cos(angle) * radius));
  }
  return points;
}

export { RADIUS_PICTURE_HEIGHT, RADIUS_PICTURE_WIDTH, circleOutline, worldToScreen };
