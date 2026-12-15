const SET_FORMATS = {
  build: "application/x-pobrs-build-set",
  shared: "application/x-pobrs-shared-item-set",
} as const;

type SetListSource = keyof typeof SET_FORMATS;

interface SetDrag {
  readonly source: SetListSource;
  readonly id: number;
}

type ReadDragData = Readonly<Pick<DataTransfer, "getData" | "types">>;
type WriteDragData = Readonly<Pick<DataTransfer, "setData">>;

function sourceOf({ types }: ReadDragData): SetListSource | undefined {
  if (types.includes(SET_FORMATS.build)) {
    return "build";
  }
  if (types.includes(SET_FORMATS.shared)) {
    return "shared";
  }
  return undefined;
}

function writeSetDrag(data: WriteDragData, source: SetListSource, id: number): void {
  data.setData(SET_FORMATS[source], String(id));
}

function readSetDrag(data: ReadDragData): SetDrag | undefined {
  const source = sourceOf(data);
  if (source === undefined) {
    return undefined;
  }
  const id = Number(data.getData(SET_FORMATS[source]));
  if (!Number.isSafeInteger(id)) {
    return undefined;
  }
  return { id, source };
}

export { readSetDrag, sourceOf, writeSetDrag };
export type { ReadDragData, SetDrag, SetListSource, WriteDragData };
