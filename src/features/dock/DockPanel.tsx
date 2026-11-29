import { MenuOutlined } from "@ant-design/icons";
import { Button, Dropdown } from "antd";
import type { MenuProps } from "antd";
import { memo, useCallback, useMemo, useRef, useState } from "react";
import type {
  PointerEvent as ReactPointerEvent,
  ReactNode,
  RefObject,
} from "react";

/** 停靠形态：`collapsed` 是停靠态下的收合，不是第三种定位（I89 S1）。 */
export type DockMode = "docked" | "floating" | "collapsed";

const DOCK_MODES: readonly DockMode[] = ["docked", "floating", "collapsed"];

/** 停靠槽位：停靠时由页面栅格列决定，悬浮时只用于初始位与语义标记（I89 S2）。 */
export type DockSlot = "left" | "right";

/** 悬浮位移：相对漫游容器左上角，停靠态不参与布局（I89 S3）。 */
export interface DockOffset {
  x: number;
  y: number;
}

/** 顶部菜单的三项即三种形态，文案由消费方翻译后传入（I89 C6）。 */
export interface DockPanelLabels {
  menu: string;
  docked: string;
  floating: string;
  collapsed: string;
}

/** 外观全部由消费方的 CSS 模块提供：壳不认识画布或编排语义（I89 C2）。 */
export interface DockPanelClassNames {
  root: string;
  head: string;
  grip: string;
  title: string;
  menu: string;
}

/** 悬浮面板与漫游容器边缘的最小间距（I89 L5）。 */
export const DOCK_MARGIN = 12;

export interface DockPanelProps {
  slot: DockSlot;
  mode: DockMode;
  title: string;
  offset: DockOffset;
  labels: DockPanelLabels;
  classNames: DockPanelClassNames;
  /** 漫游容器：夹取边界显式取自它，不再用 `offsetParent` 隐式推导（I89 T3）。 */
  boundsRef: RefObject<HTMLElement | null>;
  onMode: (mode: DockMode) => void;
  onOffset: (offset: DockOffset) => void;
  children?: ReactNode;
}

interface DragState {
  pointerId: number;
  startX: number;
  startY: number;
  origin: DockOffset;
  bounds: DOMRect;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), Math.max(max, min));
}

/**
 * 停靠坞外壳：标题行、拖动柄、收起开关、夹取与拖动中的层级抬升。
 * 只做形态与位移，不渲染内容、不读写业务状态；内容与外观都由消费方给（I89 §6）。
 */
function DockPanelImpl({
  slot,
  mode,
  title,
  offset,
  labels,
  classNames,
  boundsRef,
  onMode,
  onOffset,
  children,
}: DockPanelProps) {
  const rootRef = useRef<HTMLElement | null>(null);
  const dragRef = useRef<DragState | null>(null);
  const [dragging, setDragging] = useState(false);
  const floating = mode === "floating";
  /** 停靠态由栅格列排版，位移不参与；悬浮与收合仍沿用上次的位移。 */
  const positioned = mode !== "docked";

  /** 三项菜单与 `DOCK_MODES` 同序；键即形态，选中项由 antd 打勾。 */
  const menuProps = useMemo<MenuProps>(
    () => ({
      items: DOCK_MODES.map((value) => ({ key: value, label: labels[value] })),
      selectable: true,
      selectedKeys: [mode],
      onClick: ({ key }) => {
        const next = DOCK_MODES.find((value) => value === key);
        if (next !== undefined) onMode(next);
      },
    }),
    [labels, mode, onMode],
  );

  const handleHeadDown = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      if (!floating || event.button !== 0) return;
      const panel = rootRef.current;
      const host = boundsRef.current;
      if (!panel || !host) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      dragRef.current = {
        pointerId: event.pointerId,
        startX: event.clientX,
        startY: event.clientY,
        origin: offset,
        bounds: host.getBoundingClientRect(),
      };
      setDragging(true);
    },
    [boundsRef, floating, offset],
  );

  const handleHeadMove = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      const drag = dragRef.current;
      if (!drag || drag.pointerId !== event.pointerId) return;
      const panel = rootRef.current;
      if (!panel) return;
      const maxX = drag.bounds.width - panel.offsetWidth - DOCK_MARGIN;
      const maxY = drag.bounds.height - panel.offsetHeight - DOCK_MARGIN;
      onOffset({
        x: clamp(
          drag.origin.x + event.clientX - drag.startX,
          -DOCK_MARGIN,
          maxX,
        ),
        y: clamp(
          drag.origin.y + event.clientY - drag.startY,
          -DOCK_MARGIN,
          maxY,
        ),
      });
    },
    [onOffset],
  );

  const handleHeadUp = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      const drag = dragRef.current;
      if (!drag || drag.pointerId !== event.pointerId) return;
      dragRef.current = null;
      setDragging(false);
    },
    [],
  );

  return (
    <aside
      ref={rootRef}
      className={classNames.root}
      aria-label={title}
      data-dock-panel="true"
      data-dock-slot={slot}
      data-dock-mode={mode}
      data-dock-dragging={dragging ? "true" : "false"}
      style={
        positioned
          ? { transform: `translate(${offset.x}px, ${offset.y}px)` }
          : undefined
      }
    >
      <div
        className={classNames.head}
        onPointerDown={handleHeadDown}
        onPointerMove={handleHeadMove}
        onPointerUp={handleHeadUp}
        onPointerCancel={handleHeadUp}
      >
        <span className={classNames.grip} aria-hidden="true">
          <i />
          <i />
          <i />
        </span>
        <span className={classNames.title}>{title}</span>
        <Dropdown menu={menuProps} trigger={["click"]} placement="bottomRight">
          <Button
            type="text"
            size="small"
            className={classNames.menu}
            icon={<MenuOutlined />}
            aria-label={labels.menu}
            aria-haspopup="menu"
            onPointerDown={(event) => event.stopPropagation()}
          />
        </Dropdown>
      </div>
      {children}
    </aside>
  );
}

export const DockPanel = memo(DockPanelImpl);
