import { MenuOutlined, MinusOutlined, PlusOutlined } from "@ant-design/icons";
import { Button, Dropdown } from "antd";
import type { MenuProps } from "antd";
import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type {
  PointerEvent as ReactPointerEvent,
  ReactNode,
  RefObject,
} from "react";

/**
 * 面板形态只有两值：折叠是面板自身的能力，不是第三种形态（I89 T4 / J20 / T8）。
 * 面板收起由 `minimized` 布尔表达，停靠 / 悬浮两形态都可收起。
 */
export type DockMode = "docked" | "floating";

/** 停靠区域：左 / 右 / 底，栅格位置由枚举静态决定（I89 T2 / S1）。 */
export type DockArea = "left" | "right" | "bottom";

/** 悬浮位移：相对漫游容器左上角，停靠态不参与布局（I89 S3）。 */
export interface DockOffset {
  x: number;
  y: number;
}

/**
 * 停靠态拾起手势的上报内容（I89 U12）：坐标与面板矩形都是按下瞬间的读数，
 * 面板转悬浮后会被重新挂载，消费方必须此刻就把落点所需的数据取走。
 */
export interface DockPickup {
  pointerId: number;
  clientX: number;
  clientY: number;
  rect: DOMRect;
}

/** 松手落点：只给坐标，区域矩形由消费方缓存与命中，壳不感知区域几何（I89 C10 / U12）。 */
export interface DockDropPoint {
  clientX: number;
  clientY: number;
}

/** 夹取到 `[min, max]`；上限小于下限时退化为下限，指针越界也不会翻负（I89 L2 / T5）。 */
export function clampDockValue(
  value: number,
  min: number,
  max: number,
): number {
  return Math.min(Math.max(value, min), Math.max(max, min));
}

/** 顶部菜单：三个区域 + 悬浮，文案由消费方翻译后传入（I89 C3 / C7）。 */
export interface DockPanelLabels {
  menu: string;
  floating: string;
  left: string;
  right: string;
  bottom: string;
  /** 面板自身收起的动作名：展开时点它收起，收起时点它展开（I89 T8）。 */
  minimize: string;
  expand: string;
}

/** 外观全部由消费方的 CSS 模块提供：壳不认识画布或编排语义（I89 C2）。 */
export interface DockPanelClassNames {
  root: string;
  head: string;
  grip: string;
  title: string;
  menu: string;
  toggle: string;
  /** 内容容器：收起时隐藏但不卸载（I89 T8 / U13）。 */
  body: string;
}

/** 悬浮面板与漫游容器边缘的最小间距（I89 L2 / L5）。 */
export const DOCK_MARGIN = 12;

/** 菜单项顺序：先三个区域，再悬浮；键即区域枚举或悬浮态。 */
const DOCK_MENU_KEYS: readonly (DockArea | "floating")[] = [
  "left",
  "right",
  "bottom",
  "floating",
];

export interface DockPanelProps {
  mode: DockMode;
  /** 停靠时的区域；悬浮时只作为「回落目标」保留（I89 S3）。 */
  area: DockArea;
  title: string;
  offset: DockOffset;
  labels: DockPanelLabels;
  classNames: DockPanelClassNames;
  /** 漫游容器：夹取边界显式取自它，不再用 `offsetParent` 隐式推导（I89 T5）。 */
  boundsRef: RefObject<HTMLElement | null>;
  /** 拖动中的层级抬升（I89 Z3）；页面接管的拾起手势也靠它维持同一外观。 */
  dragging?: boolean;
  /** 停靠态按下标题行即上报拾起，由消费方转悬浮并接管跟随与落点（I89 U12）。 */
  onPickup?: (pickup: DockPickup) => void;
  /** 悬浮态拖动松手上报落点，由消费方判定停靠区域（I89 U12）。 */
  onDrop?: (point: DockDropPoint) => void;
  onMode: (mode: DockMode) => void;
  onArea: (area: DockArea) => void;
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
  return clampDockValue(value, min, max);
}

/**
 * 停靠坞外壳：标题行、拖动柄、形态菜单、夹取与拖动中的层级抬升。
 * 只做形态与位移，不渲染内容、不读写业务状态；内容与外观都由消费方给（I89 §6）。
 */
function DockPanelImpl({
  mode,
  area,
  title,
  offset,
  labels,
  classNames,
  boundsRef,
  dragging: draggingProp,
  onPickup,
  onDrop,
  onMode,
  onArea,
  onOffset,
  children,
}: DockPanelProps) {
  const rootRef = useRef<HTMLElement | null>(null);
  const dragRef = useRef<DragState | null>(null);
  const [dragging, setDragging] = useState(false);
  /** 面板自身的收起状态：只有悬浮态才有意义（I89 T8 / S6）。 */
  const [minimized, setMinimized] = useState(false);
  /**
   * 形态菜单的展开态由壳持有：弹层挂在 body 下的 portal，位置在打开那一刻算定，
   * 面板移动时不会跟随；标题行按下又必须 `preventDefault`（U12），
   * 连带取消了兼容鼠标事件，antd 的「点外部关闭」也就收不到，菜单会停在原地。
   */
  const [menuOpen, setMenuOpen] = useState(false);
  const floating = mode === "floating";
  /** 停靠态一律展开：收起按钮只在悬浮态出现，切回停靠即自动展开（I89 T8）。 */
  const collapsed = floating && minimized;
  /** 停靠态由区域栅格排版，位移不参与；悬浮态读位移（I89 L3 / S3）。 */
  const positioned = floating;
  const selectedKey = floating ? "floating" : area;

  /** 菜单即「悬浮 + 三个区域」；选中项由 antd 打勾，点区域即停靠该区域。 */
  const menuProps = useMemo<MenuProps>(
    () => ({
      items: DOCK_MENU_KEYS.map((key) => ({ key, label: labels[key] })),
      selectable: true,
      selectedKeys: [selectedKey],
      onClick: ({ key }) => {
        if (key === "floating") {
          onMode("floating");
          return;
        }
        const next = DOCK_MENU_KEYS.find((value) => value === key);
        if (next === undefined || next === "floating") return;
        onArea(next);
        onMode("docked");
      },
    }),
    [labels, onArea, onMode, selectedKey],
  );

  const handleHeadDown = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      if (event.button !== 0) return;
      /**
       * 形态菜单的弹层挂在 body 下的 portal，但 React 合成事件仍沿组件树冒泡到标题行：
       * 菜单项按下会被当成「按下标题行拾起」，面板转悬浮并互斥回落其它面板。
       * 只接受真正落在标题行子树内的按下，弹层内的按下留给菜单自己（I89 U12）。
       */
      if (!event.currentTarget.contains(event.target as Node)) return;
      const panel = rootRef.current;
      const host = boundsRef.current;
      if (!panel || !host) return;
      /** 标题行是拖动柄：阻止默认，避免拖过其它区域时把文本一起选中（I89 U12）。 */
      event.preventDefault();
      /** 面板要动了，菜单必须同批收起：弹层不跟 transform，留在原地就是「面板走了菜单还在」（I89 U16）。 */
      setMenuOpen(false);
      /** 两种形态都在按下时上报：消费方此刻缓存区域矩形（I89 C10 / U12）。 */
      onPickup?.({
        pointerId: event.pointerId,
        clientX: event.clientX,
        clientY: event.clientY,
        rect: panel.getBoundingClientRect(),
      });
      /** 停靠态：转悬浮与跟随由消费方接管，壳不启动自己的拖动会话（I89 U12）。 */
      if (!floating) return;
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
    [boundsRef, floating, offset, onPickup],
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
      /** 松手交给消费方判定落点：命中区域即停靠，未命中保持悬浮（I89 U12）。 */
      onDrop?.({ clientX: event.clientX, clientY: event.clientY });
    },
    [onDrop],
  );

  /**
   * 悬浮态按 Esc 回到上次所在区域（I89 U2 / A4）。
   * 只响应焦点或指针落在本面板内的事件：全局面板都在监听，不设范围会让
   * 别处的 Esc（关下拉、关弹窗）顺带把面板收回去。
   */
  useEffect(() => {
    if (!floating) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      const panel = rootRef.current;
      if (!panel || !panel.contains(event.target as Node | null)) return;
      onMode("docked");
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [floating, onMode]);

  /**
   * 拖动期间锁住全局文本选择：指针会扫过其它区域，不锁就会连带选中它们的文本。
   * 覆盖壳内拖动与页面接管的拾起两种链路（`draggingProp`），松手 / 取消即还原。
   */
  useEffect(() => {
    if (!dragging && !draggingProp) return;
    const previous = document.body.style.userSelect;
    document.body.style.userSelect = "none";
    return () => {
      document.body.style.userSelect = previous;
    };
  }, [dragging, draggingProp]);

  /**
   * 面板被外部搬动时（换区域、转形态、页面接管拖动改位移）同样要收菜单：
   * 弹层位置只在打开时算一次，面板动了它不跟（I89 U16）。
   */
  useEffect(() => {
    setMenuOpen(false);
  }, [mode, area, offset.x, offset.y, dragging, draggingProp]);

  return (
    <aside
      ref={rootRef}
      className={classNames.root}
      aria-label={title}
      data-dock-panel
      data-dock-area={area}
      data-dock-mode={mode}
      data-dock-minimized={collapsed ? "true" : "false"}
      data-dock-dragging={dragging || draggingProp ? "true" : "false"}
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
        {floating ? (
          <Button
            type="text"
            size="small"
            className={classNames.toggle}
            icon={minimized ? <PlusOutlined /> : <MinusOutlined />}
            aria-label={minimized ? labels.expand : labels.minimize}
            aria-expanded={!minimized}
            onPointerDown={(event) => event.stopPropagation()}
            onClick={() => setMinimized((value) => !value)}
          />
        ) : null}
        <Dropdown
          menu={menuProps}
          trigger={["click"]}
          placement="bottomRight"
          open={menuOpen}
          onOpenChange={setMenuOpen}
        >
          <Button
            type="text"
            size="small"
            className={classNames.menu}
            icon={<MenuOutlined />}
            aria-label={labels.menu}
            aria-haspopup="menu"
            aria-expanded={menuOpen}
            onPointerDown={(event) => event.stopPropagation()}
          />
        </Dropdown>
      </div>
      <div className={classNames.body}>{children}</div>
    </aside>
  );
}

export const DockPanel = memo(DockPanelImpl);
