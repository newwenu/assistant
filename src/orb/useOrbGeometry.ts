import { useCallback, useEffect, useRef } from "react";

import type { OrbConf } from "@/settings/core/types/confTypes";
import {
  getConfValue,
  useConfGroup,
} from "@/settings/core/runtime/useConfGroup";
import { createLogger } from "@/services/system/logger";
import { orbService } from "../services/desktop/orbService";
import type { OrbBallGeometry } from "../stores/orbStore";
import { useOrbStore } from "../stores/orbStore";
import type { MascotSize } from "../mascot/core/types";
import {
  ORB_BALL_FALLBACK,
  ORB_BALL_LONG_EDGE,
  ORB_BALL_MIN_SHORT_EDGE,
  ORB_CHROME_INSET,
} from "../config/constants";

const log = createLogger("useOrbGeometry");

function isUsableBallEdge(value: number | null | undefined): value is number {
  if (value == null || !Number.isFinite(value)) return false;
  return value >= ORB_BALL_MIN_SHORT_EDGE && value <= ORB_BALL_LONG_EDGE;
}

/** 由球尺寸派生窗口尺寸：与后端 `window_size` 同式，不做比例推导。 */
export function geometryFromBall(
  ballWidth: number,
  ballHeight: number,
): OrbBallGeometry {
  return {
    ballWidth,
    ballHeight,
    windowWidth: ballWidth + 2 * ORB_CHROME_INSET,
    windowHeight: ballHeight + 2 * ORB_CHROME_INSET,
  };
}

/** conf 里的球尺寸只在合法区间内被采信，否则正方形兜底。 */
export function geometryFromEdges(
  ballWidth: number | null | undefined,
  ballHeight: number | null | undefined,
): OrbBallGeometry {
  const width = isUsableBallEdge(ballWidth)
    ? ballWidth
    : ORB_BALL_FALLBACK.width;
  const height = isUsableBallEdge(ballHeight)
    ? ballHeight
    : ORB_BALL_FALLBACK.height;
  return geometryFromBall(width, height);
}

export function geometryFromConf(
  conf: OrbConf | null | undefined,
): OrbBallGeometry {
  return geometryFromEdges(conf?.ballWidth, conf?.ballHeight);
}

export interface GeometryReporterOptions {
  apply: (width: number, height: number) => Promise<OrbBallGeometry>;
  onGeometry: (geometry: OrbBallGeometry) => void;
  onError?: (error: unknown) => void;
}

export interface GeometryReporter {
  report: (size: MascotSize) => void;
}

/**
 * 串行化上报：同一时刻只允许一个请求在飞，后到的尺寸覆盖待发送值。
 *
 * 切换渲染器时可能连续上报多次，合并后只发最后一组，避免打爆 IPC。
 */
export function createGeometryReporter({
  apply,
  onGeometry,
  onError,
}: GeometryReporterOptions): GeometryReporter {
  let inFlight = false;
  let pending: { width: number; height: number } | null = null;

  const pump = async () => {
    inFlight = true;
    while (pending !== null) {
      const next = pending;
      pending = null;
      try {
        const geometry = await apply(next.width, next.height);
        onGeometry(geometry);
      } catch (error) {
        onError?.(error);
      }
    }
    inFlight = false;
  };

  return {
    report(size: MascotSize) {
      const width = Math.round(size.width);
      const height = Math.round(size.height);
      if (!Number.isFinite(width) || !Number.isFinite(height)) return;
      if (width <= 0 || height <= 0) return;
      pending = { width, height };
      if (!inFlight) void pump();
    },
  };
}

export interface UseOrbGeometryReturn {
  reportIntrinsic: (size: MascotSize) => void;
}

export function useOrbGeometry(): UseOrbGeometryReturn {
  const reporterRef = useRef<GeometryReporter | null>(null);

  if (reporterRef.current === null) {
    reporterRef.current = createGeometryReporter({
      apply: (width, height) => orbService.applyOrbArtboardSize(width, height),
      onGeometry: (geometry) =>
        useOrbStore.getState().setBallGeometry(geometry),
      onError: (error) => log.warn("apply_orb_artboard_size failed", error),
    });
  }

  const initializedRef = useRef(false);
  useEffect(() => {
    if (initializedRef.current) return;
    initializedRef.current = true;
    useOrbStore
      .getState()
      .setBallGeometry(geometryFromConf(getConfValue("orb")));
  }, []);

  const orbConf = useConfGroup("orb");
  const confBallWidth = orbConf?.ballWidth ?? null;
  const confBallHeight = orbConf?.ballHeight ?? null;
  useEffect(() => {
    useOrbStore
      .getState()
      .setBallGeometry(geometryFromEdges(confBallWidth, confBallHeight));
  }, [confBallWidth, confBallHeight]);

  const reportIntrinsic = useCallback((size: MascotSize) => {
    reporterRef.current?.report(size);
  }, []);

  return { reportIntrinsic };
}
