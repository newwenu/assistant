import React, { useCallback, useEffect, useRef, useState } from "react";
import { ORB_CHROME_INSET } from "../config/constants";
import { useOrbStore } from "../stores/orbStore";
import { useOrbDrag } from "./OrbDrag";
import { useOrbCursor } from "./orbCursor";
import { collapseOrbOnInit } from "./OrbExpand";
import { useOrbConfSync } from "./useOrbConfSync";
import { useOrbGeometry } from "./useOrbGeometry";
import {
  MascotRenderer,
  asRendererId,
  hexToArgb,
  useMascotStore,
} from "../mascot";
import { buildRendererConfig } from "../mascot/core/mascotConfig";
import { useConfGroup } from "@/settings/core/runtime/useConfGroup";

export const OrbBall: React.FC = () => {
  const { ready: confReady } = useOrbConfSync();
  const { reportIntrinsic } = useOrbGeometry();
  const isExpanded = useOrbStore((s) => s.isExpanded);
  const isHovering = useOrbStore((s) => s.isHovering);
  const isDragging = useOrbStore((s) => s.isDragging);
  const isBallVisible = useOrbStore((s) => s.isBallVisible);
  const expandDirection = useOrbStore((s) => s.expandDirection);
  const expandVertical = useOrbStore((s) => s.expandVertical);
  const ballWidth = useOrbStore((s) => s.ballWidth);
  const ballHeight = useOrbStore((s) => s.ballHeight);
  const windowWidth = useOrbStore((s) => s.windowWidth);
  const windowHeight = useOrbStore((s) => s.windowHeight);
  const setHovering = useOrbStore((s) => s.setHovering);
  const mascotFace = useMascotStore((s) => s.face);
  const mascotScene = useMascotStore((s) => s.scene);
  const mascotConf = useConfGroup("mascot");
  const {
    activePointerType,
    isPressed,
    isMenuOpen,
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onPointerCancel,
    onPointerLeave: onDragPointerLeave,
    onLostPointerCapture,
    onContextMenu,
  } = useOrbDrag();
  const hitboxRef = useOrbCursor(mascotConf?.primaryColor);

  const [settled, setSettled] = useState(false);
  const [settledIn, setSettledIn] = useState(false);
  const initGuardRef = useRef(false);
  const confReadyRef = useRef(confReady);
  confReadyRef.current = confReady;
  useEffect(() => {
    if (initGuardRef.current) return;
    initGuardRef.current = true;
    void (async () => {
      await confReadyRef.current;
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          void collapseOrbOnInit().then(() => {
            requestAnimationFrame(() => {
              setSettled(true);
              setSettledIn(true);
              requestAnimationFrame(() => setSettledIn(false));
            });
          });
        });
      });
    })();
  }, []);

  const handlePointerEnter = useCallback(
    (e: React.PointerEvent<HTMLElement>) => {
      if (!settled) return;
      if (e.pointerType !== "mouse") return;
      setHovering(true);
    },
    [setHovering, settled],
  );

  const handlePointerLeave = useCallback(() => {
    setHovering(false);
  }, [setHovering]);

  const handleHitboxLeave = useCallback(
    (e: React.PointerEvent<HTMLElement>) => {
      onDragPointerLeave(e);
      handlePointerLeave();
    },
    [handlePointerLeave, onDragPointerLeave],
  );

  const ballLeft =
    isExpanded && expandDirection === "left"
      ? `calc(100% - ${ORB_CHROME_INSET + ballWidth}px)`
      : 0;
  const ballTop =
    isExpanded && expandVertical === "up"
      ? `calc(100% - ${ORB_CHROME_INSET + ballHeight}px)`
      : 0;

  const stateClass = isDragging
    ? "orb-dragging"
    : isPressed
      ? "orb-pressed"
      : isHovering
        ? "orb-hover"
        : "orb-idle";
  const touchClass =
    activePointerType === "touch" || activePointerType === "pen"
      ? " orb-touch"
      : "";

  return (
    <div
      ref={hitboxRef}
      className={`orb-hitbox${!isBallVisible ? " orb-ball-hidden" : ""}${!settled ? " orb-settling" : ""}${settledIn ? " orb-settled-in" : ""}${touchClass}${isMenuOpen ? " orb-menu" : ""} ${stateClass}`}
      style={{
        position: "absolute",
        top: ballTop,
        left: ballLeft,
        width: windowWidth,
        height: windowHeight,
        zIndex: 1,
      }}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerCancel}
      onLostPointerCapture={onLostPointerCapture}
      onContextMenu={onContextMenu}
      onPointerEnter={handlePointerEnter}
      onPointerLeave={handleHitboxLeave}
    >
      <MascotRenderer
        renderer={asRendererId(mascotConf?.renderer ?? "svg")}
        face={mascotFace}
        scene={mascotScene ?? undefined}
        size={{ width: ballWidth, height: ballHeight }}
        primaryColor={hexToArgb(mascotConf?.primaryColor)}
        secondaryColor={hexToArgb(mascotConf?.secondaryColor)}
        rendererConfig={
          mascotConf ? buildRendererConfig(mascotConf) : undefined
        }
        onIntrinsicSize={reportIntrinsic}
      />
    </div>
  );
};
