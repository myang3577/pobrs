// Upstream `SkillListControl`: "Socket Groups:" list with New, Delete All, Delete, drag-and-drop,
// Hover tooltips, mouse shortcuts, and keyboard shortcuts.

import type { BuildView, Game, ItemView, SkillGroupView } from "../../../backend/types";
import { useCallback, useMemo, useRef, useState } from "react";
import type { JSX } from "react";
import type { LoadGemStates } from "../group-header/SkillGroupTooltip";
import { SkillGroupTooltip } from "../group-header/SkillGroupTooltip";
import type { SlotItemHint } from "../../../assets/ui-art/resolvers/slot-art";
import { SocketGroupConfirmModal } from "./SocketGroupConfirmModal";
import { SocketGroupHeader } from "./SocketGroupHeader";
import type { SocketGroupListActions } from "./use-socket-group-list";
import type { SocketGroupModalState } from "./SocketGroupConfirmModal";
import { SocketGroupRow } from "./SocketGroupRow";
import { socketGroupDisplayLabel } from "./group-row-format";
import { useSocketGroupList } from "./use-socket-group-list";
import { withKeys } from "../../../shared/with-keys";

const EMPTY_LIST = 0;
const FIRST_GROUP = 1;
const LIST_TAB_INDEX = 0;
const NO_GROUPS: readonly SkillGroupView[] = [];

interface SocketGroupListProps {
  readonly build: BuildView | undefined;
  readonly game: Game;
  readonly buildRevision: number;
  readonly selectedIndex: number | undefined;
  readonly loadGemStates: LoadGemStates;
  readonly onSelect: (index: number | undefined) => void;
  readonly onNewGroup: () => Promise<void>;
  readonly onDeleteGroup: (index: number) => Promise<void>;
  readonly onDeleteAll: () => Promise<void>;
  readonly onMoveGroup: (fromIndex: number, toIndex: number) => Promise<void>;
  readonly onToggleGroup: (index: number) => Promise<boolean>;
  readonly onSetMain: (mainSocketGroup: number) => Promise<boolean>;
  readonly onSetFullDps: (index: number, includeInFullDps: boolean) => Promise<boolean>;
}

function itemBySlotRecord(items: readonly ItemView[]): Readonly<Record<string, SlotItemHint>> {
  const entries = items.map((item): readonly [string, SlotItemHint] => [
    item.slot,
    { raw: item.raw, title: item.title },
  ]);
  return Object.fromEntries(entries);
}

function groupAt(
  groups: readonly SkillGroupView[],
  index: number | undefined,
): SkillGroupView | undefined {
  if (index === undefined) {
    return undefined;
  }
  return groups[index];
}

function slotItemFor(
  slotItems: Readonly<Record<string, SlotItemHint>>,
  slot: string | null,
): SlotItemHint | undefined {
  if (slot === null) {
    return undefined;
  }
  return slotItems[slot];
}

interface SocketGroupController {
  readonly events: ReturnType<typeof useSocketGroupList>;
  readonly groups: readonly SkillGroupView[];
  readonly hoveredIndex: number | undefined;
  readonly modal: SocketGroupModalState | undefined;
  readonly handleCloseModal: () => void;
  readonly handleNew: () => void;
  readonly handleDeleteAll: () => void;
  readonly handleDelete: () => void;
}

function useSocketGroupController(props: SocketGroupListProps): SocketGroupController {
  const groups = useMemo(() => props.build?.skills ?? NO_GROUPS, [props.build?.skills]);
  const evaluated = props.build?.evaluated ?? false;
  const [hoveredIndex, setHoveredIndex] = useState<number>();
  const [modal, setModal] = useState<SocketGroupModalState>();
  const handleCloseModal = useCallback(() => {
    setModal(undefined);
  }, []);
  const {
    onDeleteGroup,
    onMoveGroup,
    onNewGroup,
    onSelect,
    onSetFullDps,
    onSetMain,
    onToggleGroup,
    selectedIndex,
  } = props;

  const requestDelete = useCallback(
    (index: number) => {
      const group = groups[index];
      if (group === undefined) {
        return;
      }
      if (group.source !== null) {
        setModal({ kind: "cannot-delete" });
      } else if (group.gems.length === EMPTY_LIST) {
        void onDeleteGroup(index);
      } else {
        setModal({ index, kind: "delete-one", label: socketGroupDisplayLabel(group, evaluated) });
      }
    },
    [evaluated, groups, onDeleteGroup],
  );

  const actions = useMemo<SocketGroupListActions>(
    () => ({
      groups,
      onHover: setHoveredIndex,
      onMoveGroup: (fromIndex: number, toIndex: number): void => {
        void onMoveGroup(fromIndex, toIndex);
      },
      onRequestDelete: requestDelete,
      onSelect,
      onSetMain: (mainGroup: number): void => {
        void onSetMain(mainGroup);
      },
      onToggleFullDps: (index: number): void => {
        const group = groups[index];
        if (group !== undefined) {
          void onSetFullDps(index, !group.include_in_full_dps);
        }
      },
      onToggleGroup: (index: number): void => {
        void onToggleGroup(index);
      },
      selectedIndex,
    }),
    [
      groups,
      onMoveGroup,
      onSelect,
      onSetFullDps,
      onSetMain,
      onToggleGroup,
      requestDelete,
      selectedIndex,
    ],
  );

  return {
    events: useSocketGroupList(actions),
    groups,
    handleCloseModal,
    handleDelete: useCallback(() => {
      if (selectedIndex !== undefined) {
        requestDelete(selectedIndex);
      }
    }, [requestDelete, selectedIndex]),
    handleDeleteAll: useCallback(() => {
      setModal({ kind: "delete-all" });
    }, []),
    handleNew: useCallback(() => {
      void onNewGroup();
    }, [onNewGroup]),
    hoveredIndex,
    modal,
  };
}

function SocketGroupList(props: SocketGroupListProps): JSX.Element {
  const { build, game, buildRevision, selectedIndex, loadGemStates, onDeleteAll, onDeleteGroup } =
    props;
  const ctrl = useSocketGroupController(props);
  const listRef = useRef<HTMLDivElement>(null);
  const slotItems = useMemo(() => itemBySlotRecord(build?.items ?? []), [build?.items]);
  const selectedGroup = groupAt(ctrl.groups, selectedIndex);
  const hoveredGroup = groupAt(ctrl.groups, ctrl.hoveredIndex);
  const keyedGroups = withKeys(ctrl.groups, (group) => group.slot ?? "none");
  const canEdit = build !== undefined;

  return (
    <section className="socket-groups-section" aria-label="Socket Groups">
      <SocketGroupHeader
        canEdit={canEdit}
        canDeleteAll={canEdit && ctrl.groups.length > EMPTY_LIST}
        canDeleteSelected={canEdit && selectedGroup !== undefined && selectedGroup.source === null}
        onNew={ctrl.handleNew}
        onDeleteAll={ctrl.handleDeleteAll}
        onDelete={ctrl.handleDelete}
      />
      <div className="socket-groups-body" onMouseLeave={ctrl.events.handleMouseLeave}>
        <div
          ref={listRef}
          className="socket-group-list"
          role="listbox"
          aria-label="Socket Groups:"
          tabIndex={LIST_TAB_INDEX}
          onClick={ctrl.events.handleClick}
          onContextMenu={ctrl.events.handleContextMenu}
          onKeyDown={ctrl.events.handleKeyDown}
          onDragStart={ctrl.events.handleDragStart}
          onDragOver={ctrl.events.handleDragOver}
          onDrop={ctrl.events.handleDrop}
          onMouseMove={ctrl.events.handleMouseMove}
        >
          <ul role="presentation">
            {keyedGroups.map(({ key, item }: Readonly<(typeof keyedGroups)[number]>, index) => (
              <SocketGroupRow
                key={key}
                group={item}
                index={index}
                game={game}
                evaluated={build?.evaluated ?? false}
                isMain={(build?.main_socket_group ?? EMPTY_LIST) === index + FIRST_GROUP}
                selected={selectedIndex === index}
                weaponSet={build?.weapon_set ?? FIRST_GROUP}
                slotItem={slotItemFor(slotItems, item.slot)}
              />
            ))}
          </ul>
        </div>
        {hoveredGroup !== undefined && ctrl.hoveredIndex !== undefined && (
          <SkillGroupTooltip
            group={hoveredGroup}
            groupIndex={ctrl.hoveredIndex}
            buildRevision={buildRevision}
            loadGemStates={loadGemStates}
            anchorRef={listRef}
          />
        )}
      </div>
      {ctrl.modal !== undefined && (
        <SocketGroupConfirmModal
          modal={ctrl.modal}
          onClose={ctrl.handleCloseModal}
          onConfirmDeleteAll={onDeleteAll}
          onConfirmDeleteOne={onDeleteGroup}
        />
      )}
    </section>
  );
}

export { SocketGroupList };
