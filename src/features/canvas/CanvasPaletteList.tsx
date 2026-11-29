import { memo } from "react";
import type { CardTone } from "./types";
import styles from "./canvas.module.css";

/** 放置栏拖拽的自定义 MIME：只有放置栏条目写入，视口据此识别落卡（A24）。 */
export const CARD_KIND_MIME = "application/x-canvas-card-kind";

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
}

/**
 * 放置栏内容：只列可用类别，不参与世界坐标与几何，也不管外壳形态。
 * 放置结果只进画布会话状态，不校验、不自动接线、不持久化（A24）。
 */
function CanvasPaletteListImpl({ items, onPlace }: CanvasPaletteListProps) {
  return (
    <ul className={styles.paletteList}>
      {items.map((item) => (
        <li key={item.kind}>
          <button
            type="button"
            className={styles.paletteItem}
            draggable
            aria-label={`${item.badge} · ${item.name}`}
            onDragStart={(event) => {
              event.dataTransfer.setData(CARD_KIND_MIME, item.kind);
              event.dataTransfer.effectAllowed = "copy";
            }}
            onClick={() => onPlace?.(item.kind)}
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
  );
}

export const CanvasPaletteList = memo(CanvasPaletteListImpl);
