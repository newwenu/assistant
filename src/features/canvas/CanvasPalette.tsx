import { memo, useCallback, useMemo, useState } from "react";
import type { RefObject } from "react";
import { useTranslation } from "react-i18next";
import { DockPanel } from "@/features/dock/DockPanel";
import type { DockMode, DockOffset } from "@/features/dock/DockPanel";
import { CanvasPaletteList } from "./CanvasPaletteList";
import type { CanvasPaletteItem } from "./CanvasPaletteList";
import styles from "./canvas.module.css";

export interface CanvasPaletteProps {
  /** 放置栏标题（同时是标题行拖动柄与自身无障碍名称）。 */
  title: string;
  items: readonly CanvasPaletteItem[];
  /** 漫游容器：P1 阶段仍是画布宿主，P2 起换成停靠坞层（I89 L3）。 */
  hostRef: RefObject<HTMLElement | null>;
  /** 条目被点击 / 回车：请求在视口中心落一张该类别的卡片。 */
  onPlace?: (kind: string) => void;
}

const CLASS_NAMES = {
  root: styles.palette,
  head: styles.paletteHead,
  grip: styles.paletteHeadGrip,
  title: styles.paletteTitle,
  menu: styles.paletteMenu,
};

/**
 * 放置栏：外壳交给 `DockPanel`，自己只保留形态与内容（I89 J2 / C4）。
 * 形态与位移是会话态，外泄给页面也只是为了将来按槽位排版（I89 J1）。
 */
function CanvasPaletteImpl({
  title,
  items,
  hostRef,
  onPlace,
}: CanvasPaletteProps) {
  const { t } = useTranslation();
  const [mode, setMode] = useState<DockMode>("floating");
  const [offset, setOffset] = useState<DockOffset>({ x: 0, y: 0 });
  const handleMode = useCallback((next: DockMode) => setMode(next), []);
  const handleOffset = useCallback((next: DockOffset) => setOffset(next), []);
  const labels = useMemo(
    () => ({
      menu: t("canvas.palette_menu"),
      docked: t("canvas.palette_docked"),
      floating: t("canvas.palette_floating"),
      collapsed: t("canvas.palette_collapse"),
    }),
    [t],
  );

  return (
    <DockPanel
      slot="left"
      mode={mode}
      title={title}
      offset={offset}
      labels={labels}
      classNames={CLASS_NAMES}
      boundsRef={hostRef}
      onMode={handleMode}
      onOffset={handleOffset}
    >
      {mode === "collapsed" ? null : (
        <CanvasPaletteList items={items} onPlace={onPlace} />
      )}
    </DockPanel>
  );
}

export const CanvasPalette = memo(CanvasPaletteImpl);
