import { memo, useRef } from "react";
import type { PointerEvent as ReactPointerEvent, RefObject } from "react";
import { useTranslation } from "react-i18next";
import type { CardTone, PaletteDragOut } from "./types";
import styles from "./canvas.module.css";

/** 拖出与点击的分界：位移越过 3px 即视为拖出，与视口拖拽阈值一致（§7.8）。 */
const DRAG_OUT_THRESHOLD = 3;

/** 放置栏条目：全部文案已本地化，`kind` 是画布会话里的类别标识。 */
export interface CanvasPaletteItem {
  kind: string;
  badge: string;
  name: string;
  summary: string;
  /** 类别色标：取该类别的 `kindTone`。 */
  tone: CardTone;
}

export interface CanvasPaletteListProps {
  items: readonly CanvasPaletteItem[];
  /** 条目被点击 / 回车：请求在视口中心落一张该类别的卡片。 */
  onPlace?: (kind: string) => void;
  /** 条目被拖出放置栏：把会话交给视口接管指针（I89 U10）。 */
  onDragOut?: (drag: PaletteDragOut) => void;
  /** 回收区根节点：视口据此取矩形，卡片拖回即删除（I89 C7 / U9）。 */
  trashRef?: RefObject<HTMLDivElement | null>;
  /** 卡片正被拖到回收区：内容区高亮并提示「松手删除」（I89 U8）。 */
  trashActive?: boolean;
}

/**
 * 放置栏内容：只列可用类别，不参与世界坐标与几何，也不管外壳形态。
 * 放置结果只进画布会话状态，不校验、不自动接线、不持久化（A24）。
 * 内容区同时是画布卡片的回收区（I89 T4）：标记与高亮都在本组件内，壳不感知。
 * 拖出走指针捕获而非 HTML5 拖放：Windows 上 Tauri 接管了 WebView2 的拖放处理器（I89 J19）。
 */
function CanvasPaletteListImpl({
  items,
  onPlace,
  onDragOut,
  trashRef,
  trashActive,
}: CanvasPaletteListProps) {
  const { t } = useTranslation();
  /** 单指拖出会话：按下记录起点，越过阈值才升级为拖出。 */
  const dragRef = useRef<{
    pointerId: number;
    kind: string;
    startX: number;
    startY: number;
    active: boolean;
  } | null>(null);
  /** 拖出后松手会补一个 click：吞掉它，避免既落卡又在视口中心再落一张。 */
  const swallowClickRef = useRef(false);

  const endDrag = (event: ReactPointerEvent<HTMLButtonElement>): void => {
    const drag = dragRef.current;
    if (drag === null || drag.pointerId !== event.pointerId) return;
    dragRef.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };

  return (
    <div
      ref={trashRef}
      className={styles.paletteDrop}
      data-canvas-trash
      data-trash-active={trashActive === true}
    >
      <ul className={styles.paletteList}>
        {items.map((item) => (
          <li key={item.kind}>
            <button
              type="button"
              className={styles.paletteItem}
              aria-label={`${item.badge} · ${item.name}`}
              onPointerDown={(event) => {
                if (event.button !== 0) return;
                swallowClickRef.current = false;
                dragRef.current = {
                  pointerId: event.pointerId,
                  kind: item.kind,
                  startX: event.clientX,
                  startY: event.clientY,
                  active: false,
                };
                event.currentTarget.setPointerCapture(event.pointerId);
              }}
              onPointerMove={(event) => {
                const drag = dragRef.current;
                if (drag === null || drag.pointerId !== event.pointerId) return;
                if (drag.active) return;
                if (
                  Math.hypot(
                    event.clientX - drag.startX,
                    event.clientY - drag.startY,
                  ) <= DRAG_OUT_THRESHOLD
                ) {
                  return;
                }
                drag.active = true;
                swallowClickRef.current = true;
                // 面板矩形在越过阈值时读一次：后续判定只比坐标（I89 U10）。
                const panel = event.currentTarget.closest("[data-dock-panel]");
                if (!(panel instanceof HTMLElement)) return;
                const rect = panel.getBoundingClientRect();
                onDragOut?.({
                  kind: drag.kind,
                  pointerId: drag.pointerId,
                  source: {
                    left: rect.left,
                    top: rect.top,
                    right: rect.right,
                    bottom: rect.bottom,
                  },
                });
              }}
              onPointerUp={endDrag}
              onPointerCancel={endDrag}
              onClick={() => {
                if (swallowClickRef.current) {
                  swallowClickRef.current = false;
                  return;
                }
                onPlace?.(item.kind);
              }}
            >
              <span className={styles.paletteGrip} aria-hidden="true">
                <i />
                <i />
                <i />
              </span>
              <span className={styles.paletteItemHead}>
                <span
                  className={styles.paletteItemTone}
                  data-tone={item.tone}
                  aria-hidden="true"
                />
                <span className={styles.paletteItemBadge}>{item.badge}</span>
                <span className={styles.paletteItemName}>{item.name}</span>
              </span>
              <span className={styles.paletteItemSummary} title={item.summary}>
                {item.summary}
              </span>
            </button>
          </li>
        ))}
      </ul>
      {trashActive === true ? (
        <p className={styles.paletteTrashHint} role="status">
          {t("canvas.palette_trash_hint")}
        </p>
      ) : null}
    </div>
  );
}

export const CanvasPaletteList = memo(CanvasPaletteListImpl);
