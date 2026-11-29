import { memo, useMemo } from "react";
import type { RefObject } from "react";
import { useTranslation } from "react-i18next";
import { DockPanel } from "@/features/dock/DockPanel";
import type {
  DockArea,
  DockDropPoint,
  DockMode,
  DockOffset,
  DockPickup,
} from "@/features/dock/DockPanel";
import { CanvasPaletteList } from "./CanvasPaletteList";
import type { CanvasPaletteItem } from "./CanvasPaletteList";
import type { PaletteDragOut } from "./types";
import styles from "./canvas.module.css";

export interface CanvasPaletteProps {
  /** 放置栏标题（同时是标题行拖动柄与自身无障碍名称）。 */
  title: string;
  items: readonly CanvasPaletteItem[];
  /** 面板形态与所属区域是会话态，由编排页持有，壳只做展示（I89 J1 / S5）。 */
  mode: DockMode;
  area: DockArea;
  offset: DockOffset;
  /** 漫游容器：悬浮态夹取边界取自停靠坞层（I89 L3）。 */
  boundsRef: RefObject<HTMLElement | null>;
  /** 回收区根节点：交给内容组件，视口据此判定「拖回即删除」（I89 C8）。 */
  trashRef?: RefObject<HTMLDivElement | null>;
  /** 卡片正被拖到回收区：内容区高亮并提示（I89 U8）。 */
  trashActive?: boolean;
  onMode: (mode: DockMode) => void;
  onArea: (area: DockArea) => void;
  onOffset: (offset: DockOffset) => void;
  /** 页面接管的拾起手势：转悬浮后壳会重挂载，靠它维持拖动刻度（I89 Z3）。 */
  dragging?: boolean;
  /** 标题行按下：停靠态拾起转悬浮，由编排页接管跟随（I89 U12）。 */
  onPickup?: (pickup: DockPickup) => void;
  /** 悬浮态拖动松手：编排页按落点判定停靠区域（I89 U12）。 */
  onDrop?: (point: DockDropPoint) => void;
  /** 条目被点击 / 回车：请求在视口中心落一张该类别的卡片。 */
  onPlace?: (kind: string) => void;
  /** 条目被拖出放置栏：把会话交给画布视口接管指针（I89 U10）。 */
  onDragOut?: (drag: PaletteDragOut) => void;
}

const CLASS_NAMES = {
  root: styles.palette,
  head: styles.paletteHead,
  grip: styles.paletteHeadGrip,
  title: styles.paletteTitle,
  menu: styles.paletteMenu,
  toggle: styles.paletteToggle,
  body: styles.paletteBody,
};

/**
 * 放置栏：外壳交给 `DockPanel`，自己只组装标题与条目内容（I89 J2 / C4）。
 * 形态、区域与位移由编排页传入，这里不再持有停靠状态（I89 S5）。
 */
function CanvasPaletteImpl({
  title,
  items,
  mode,
  area,
  offset,
  boundsRef,
  trashRef,
  trashActive,
  onMode,
  onArea,
  onOffset,
  dragging,
  onPickup,
  onDrop,
  onPlace,
  onDragOut,
}: CanvasPaletteProps) {
  const { t } = useTranslation();
  const labels = useMemo(
    () => ({
      menu: t("canvas.palette_menu"),
      floating: t("canvas.palette_floating"),
      left: t("canvas.palette_dock_left"),
      right: t("canvas.palette_dock_right"),
      bottom: t("canvas.palette_dock_bottom"),
      minimize: t("canvas.palette_minimize"),
      expand: t("canvas.palette_expand"),
    }),
    [t],
  );

  return (
    <DockPanel
      mode={mode}
      area={area}
      title={title}
      offset={offset}
      labels={labels}
      classNames={CLASS_NAMES}
      boundsRef={boundsRef}
      onMode={onMode}
      onArea={onArea}
      onOffset={onOffset}
      dragging={dragging}
      onPickup={onPickup}
      onDrop={onDrop}
    >
      <CanvasPaletteList
        items={items}
        onPlace={onPlace}
        onDragOut={onDragOut}
        trashRef={trashRef}
        trashActive={trashActive}
      />
    </DockPanel>
  );
}

export const CanvasPalette = memo(CanvasPaletteImpl);
