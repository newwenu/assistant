import { create } from "zustand";

export type ExpandDirection = "left" | "right";
export type ExpandVertical = "up" | "down";

export interface OrbBallGeometry {
  ballWidth: number;
  ballHeight: number;
  windowWidth: number;
  windowHeight: number;
}

interface OrbState {
  isExpanded: boolean;
  isHovering: boolean;
  isDragging: boolean;
  isBallVisible: boolean;
  keepExpanded: boolean;
  position: { x: number; y: number } | null;
  expandDirection: ExpandDirection;
  expandVertical: ExpandVertical;
  ballWidth: number;
  ballHeight: number;
  windowWidth: number;
  windowHeight: number;
  expand: () => void;
  collapse: () => void;
  setHovering: (v: boolean) => void;
  setDragging: (v: boolean) => void;
  setBallVisible: (v: boolean) => void;
  setKeepExpanded: (v: boolean) => void;
  setPosition: (pos: { x: number; y: number }) => void;
  setExpandDirection: (dir: ExpandDirection) => void;
  setExpandVertical: (v: ExpandVertical) => void;
  setBallGeometry: (g: OrbBallGeometry) => void;
}

export const useOrbStore = create<OrbState>((set) => ({
  isExpanded: false,
  isHovering: false,
  isDragging: false,
  isBallVisible: true,
  keepExpanded: false,
  position: null,
  expandDirection: "right",
  expandVertical: "down",
  ballWidth: 84,
  ballHeight: 84,
  windowWidth: 88,
  windowHeight: 88,

  expand: () => {
    set({ isExpanded: true });
  },

  collapse: () => {
    set({ isExpanded: false, isHovering: false });
  },

  setHovering: (v: boolean) => set({ isHovering: v }),
  setDragging: (v: boolean) => set({ isDragging: v }),
  setBallVisible: (v: boolean) => set({ isBallVisible: v }),
  setKeepExpanded: (v: boolean) => set({ keepExpanded: v }),
  setPosition: (pos: { x: number; y: number }) => set({ position: pos }),
  setExpandDirection: (dir: ExpandDirection) => set({ expandDirection: dir }),
  setExpandVertical: (v: ExpandVertical) => set({ expandVertical: v }),
  setBallGeometry: (g: OrbBallGeometry) =>
    set({
      ballWidth: g.ballWidth,
      ballHeight: g.ballHeight,
      windowWidth: g.windowWidth,
      windowHeight: g.windowHeight,
    }),
}));
