// Drag payload helpers for reordering rows in the Socket Groups list.

const GROUP_DRAG_FORMAT = "application/x-pobrs-skill-group";
const MIN_GROUP_INDEX = 0;

type ReadDragData = Readonly<Pick<DataTransfer, "getData" | "types">>;
type WriteDragData = Readonly<Pick<DataTransfer, "setData">>;

function hasSkillGroupDrag({ types }: ReadDragData): boolean {
  return types.includes(GROUP_DRAG_FORMAT);
}

function writeSkillGroupDrag(data: WriteDragData, index: number): void {
  data.setData(GROUP_DRAG_FORMAT, String(index));
}

function readSkillGroupDrag(data: ReadDragData): number | undefined {
  if (!hasSkillGroupDrag(data)) {
    return undefined;
  }
  const index = Number(data.getData(GROUP_DRAG_FORMAT));
  if (!Number.isSafeInteger(index) || index < MIN_GROUP_INDEX) {
    return undefined;
  }
  return index;
}

export { hasSkillGroupDrag, readSkillGroupDrag, writeSkillGroupDrag };
export type { ReadDragData, WriteDragData };
