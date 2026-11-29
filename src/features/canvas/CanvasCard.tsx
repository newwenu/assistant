import { memo } from "react";
import type { CanvasCardView, CanvasPortSide } from "./types";
import { PORT_METRICS, portSpreadOffset } from "./presets/metrics";
import styles from "./canvas.module.css";

/**
 * 运行态色带在左侧连线锚点处让位的高度（像素）：卡片左缘同时是入边落点，
 * 色带不得盖住边框中点那一小段（圆点 + 端点手柄的直径余量）。
 */
const RUN_BAND_SOCKET = PORT_METRICS.dotSize * 3;

export interface CanvasCardProps {
  card: CanvasCardView;
  selected: boolean;
  onSelect: (id: string) => void;
  /** 占位端口圆点按下：从该端口拖出新建连线（编辑层，仅落会话状态）。 */
  onPortDown?: (
    cardId: string,
    side: CanvasPortSide,
    event: React.PointerEvent<HTMLSpanElement>,
  ) => void;
}

/**
 * 卡片壳：六件构成全部在场——头部（拖拽柄 + 类别徽标 + 名称 +
 * 「示例」徽标）、主体（参数摘要 + 附加区）、端口区（圆点 + 占位类型标签）、
 * 脚部（状态药丸 + 引用 chip + 时长）、选择态、拖拽柄；轮次卡片另有出口角标与阶段轨道。
 * 只认已本地化文案、`tone` 与占位端口方位，不判断区带、行号与状态语义（§5.1 分层纪律）。
 */
function CanvasCardImpl({
  card,
  selected,
  onSelect,
  onPortDown,
}: CanvasCardProps) {
  const ports = card.ports ?? [];
  const params = card.params ?? [];
  const portGroups = groupPorts(ports);
  /** 左缘色带让位高度：按左端口展开量取，多个入端口也不压在色带上；无左端口则整条连续。 */
  const leftPortCount = ports.filter((port) => port.side === "left").length;
  const runBandSocket =
    leftPortCount === 0
      ? 0
      : (leftPortCount - 1) * PORT_METRICS.spreadStep +
        PORT_METRICS.dotSize / 2 +
        RUN_BAND_SOCKET;

  const ariaLabel = [
    card.kindBadge,
    card.title,
    card.status,
    card.body.kind === "phases"
      ? `${card.body.label} ${card.body.count}`
      : undefined,
  ]
    .filter((part): part is string => part !== undefined)
    .join(" · ");

  return (
    <button
      type="button"
      className={styles.card}
      data-canvas-card
      data-card-id={card.id}
      data-container={card.container === true}
      data-selected={selected}
      data-issue={card.issue !== undefined}
      aria-pressed={selected}
      aria-label={ariaLabel}
      title={card.issue}
      style={{
        left: card.box.x,
        top: card.box.y,
        width: card.box.w,
        height: card.box.h,
      }}
      onClick={() => onSelect(card.id)}
    >
      {card.status !== undefined && (
        <>
          <span
            className={styles.cardRunBand}
            data-tone={card.tone ?? "default"}
            data-segment="top"
            aria-hidden="true"
            style={{ bottom: `calc(50% + ${runBandSocket / 2}px)` }}
          />
          <span
            className={styles.cardRunBand}
            data-tone={card.tone ?? "default"}
            data-segment="bottom"
            aria-hidden="true"
            style={{ top: `calc(50% + ${runBandSocket / 2}px)` }}
          />
        </>
      )}
      <span className={styles.cardGrip} aria-hidden="true" />

      <span className={styles.cardHeader}>
        <span className={styles.cardKindBadge}>{card.kindBadge}</span>
        <span className={styles.cardTitle}>{card.title}</span>
        {card.exampleBadge !== undefined && (
          <span className={styles.cardExampleBadge}>{card.exampleBadge}</span>
        )}
      </span>

      <span className={styles.cardBody}>
        {params.length > 0 && (
          <span className={styles.cardParams}>
            {params.map((param, index) => (
              <span
                key={`${card.id}-param-${index}`}
                className={styles.cardParamRow}
              >
                <span className={styles.cardParamLabel}>{param.label}</span>
                <span className={styles.cardParamValue}>{param.value}</span>
              </span>
            ))}
          </span>
        )}
        <span className={styles.cardExtra} data-kind={card.body.kind}>
          {card.body.label !== "" && (
            <span className={styles.cardExtraHead}>
              <span className={styles.cardExtraLabel}>{card.body.label}</span>
              {card.body.kind === "phases" && (
                <span className={styles.cardStageCount}>{card.body.count}</span>
              )}
            </span>
          )}
          {card.body.kind === "phases" ? (
            <span className={styles.cardPhases}>
              {card.body.phases.map((phase) => (
                <span
                  key={`${card.id}-phase-${phase.id}`}
                  className={styles.cardPhaseRow}
                  data-tone={phase.tone}
                  title={`${phase.title} · ${phase.closed}/${phase.total} · ${phase.detail}`}
                >
                  <span className={styles.cardPhaseOrdinal}>
                    {phase.ordinal}
                  </span>
                  <span className={styles.cardPhaseTitle}>{phase.title}</span>
                  <span className={styles.cardPhaseProgress}>
                    <span className={styles.cardPhaseTrack}>
                      <span
                        className={styles.cardPhaseFill}
                        data-tone={phase.tone}
                        style={{
                          height: `${(phase.total === 0 ? 0 : phase.closed / phase.total) * 100}%`,
                        }}
                      />
                    </span>
                    <span className={styles.cardPhaseCount}>
                      {`${phase.closed}/${phase.total}`}
                    </span>
                  </span>
                </span>
              ))}
            </span>
          ) : card.body.kind === "subgraph" ? (
            <span className={styles.cardSubgraph} aria-hidden="true">
              {Array.from({ length: 6 }, (_, index) => (
                <span
                  key={`${card.id}-subgraph-node-${index}`}
                  className={styles.cardSubgraphNode}
                />
              ))}
              {Array.from({ length: 4 }, (_, index) => (
                <span
                  key={`${card.id}-subgraph-link-${index}`}
                  className={styles.cardSubgraphLink}
                  data-link={index}
                />
              ))}
            </span>
          ) : card.body.kind === "detail" ? (
            <span className={styles.cardDetail}>
              {card.body.rows.length > 0
                ? card.body.rows.map((row, index) => (
                    <span
                      key={`${card.id}-detail-${index}`}
                      className={styles.cardDetailRow}
                    >
                      <span className={styles.cardDetailLabel}>
                        {row.label}
                      </span>
                      <span className={styles.cardDetailValue}>
                        {row.value}
                      </span>
                    </span>
                  ))
                : card.body.emptyHint !== undefined && (
                    <span className={styles.cardDetailEmpty}>
                      {card.body.emptyHint}
                    </span>
                  )}
            </span>
          ) : (
            <span className={styles.cardPlaceholder} aria-hidden="true" />
          )}
        </span>
      </span>

      <span className={styles.cardMeta}>
        {card.status !== undefined && (
          <span
            className={styles.cardStatusPill}
            data-tone={card.tone ?? "default"}
          >
            {card.status}
          </span>
        )}
        {card.reference !== undefined && (
          <span className={styles.cardReference}>{card.reference}</span>
        )}
        {card.measure !== undefined && (
          <span className={styles.cardMeasure}>{card.measure}</span>
        )}
      </span>

      {card.exit !== undefined && card.exit !== null && (
        <span className={styles.cardExit} aria-hidden="true">
          <span className={styles.exitSwatch}>
            <span className={styles.exitGlyph} data-exit={card.exit} />
          </span>
        </span>
      )}

      {portGroups.map((group) => (
        <span
          key={`${card.id}-ports-${group.side}`}
          className={styles.cardPortGroup}
          data-side={group.side}
        >
          {group.ports.map((port, index) => (
            <span
              key={`${card.id}-port-${group.side}-${index}`}
              className={styles.cardPortDotWrap}
              style={spreadStyleOf(
                group.side,
                portOffset(index, group.ports.length),
              )}
              onPointerDown={(event) => onPortDown?.(card.id, port.side, event)}
              title={port.typeLabel}
              role="presentation"
            >
              <span
                className={styles.cardPortDot}
                data-port-side={port.side}
                aria-hidden="true"
              />
            </span>
          ))}
        </span>
      ))}
    </button>
  );
}

interface PortGroup {
  side: CanvasPortSide;
  ports: NonNullable<CanvasCardView["ports"]>;
}

/** 端口按侧分组：每侧一个业务锚点，组内圆点按固定间距展开。 */
function groupPorts(ports: NonNullable<CanvasCardView["ports"]>): PortGroup[] {
  const sides: readonly CanvasPortSide[] = ["left", "right", "top", "bottom"];
  const groups: PortGroup[] = [];
  for (const side of sides) {
    const sidePorts = ports.filter((port) => port.side === side);
    if (sidePorts.length > 0) {
      groups.push({ side, ports: sidePorts });
    }
  }
  return groups;
}

function portOffset(index: number, count: number): number {
  return portSpreadOffset(index, count);
}

/** 展开偏移：左右沿 Y、上下沿 X；子元素用相对位移，父容器保持锚点不动。 */
function spreadStyleOf(
  side: CanvasPortSide,
  offset: number,
): React.CSSProperties {
  const vertical = side === "left" || side === "right";
  return vertical ? { marginTop: offset } : { marginLeft: offset };
}

export const CanvasCard = memo(CanvasCardImpl);
