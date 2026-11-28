import type { MascotSize } from "./types";

export interface MascotBoxStyle {
  width: string;
  height: string;
}

function toCssLength(value: number | string): string {
  return typeof value === "number" ? `${value}px` : value;
}

/**
 * 把渲染器 `size` 归一到 CSS 宽高。
 *
 * 数字与字符串保持原有正方形语义（宽高同值），对象形式承载非正方形尺寸。
 */
export function toBoxStyle(
  size: number | string | MascotSize | undefined,
  fallback: number | string = "100%",
): MascotBoxStyle {
  if (size === undefined) {
    const value = toCssLength(fallback);
    return { width: value, height: value };
  }
  if (typeof size === "object") {
    return { width: `${size.width}px`, height: `${size.height}px` };
  }
  const value = toCssLength(size);
  return { width: value, height: value };
}
