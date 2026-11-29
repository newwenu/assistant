import { MinusOutlined } from "@ant-design/icons";
import { Button } from "antd";
import { Children, memo } from "react";
import type { ReactNode } from "react";
import type { DockArea as DockAreaName } from "./DockPanel";

/** 区域文案：区域名 + 展开 / 折叠动作名，由消费方翻译后传入（I89 C1 / C7）。 */
export interface DockAreaLabels {
  name: string;
  expand: string;
  collapse: string;
}

/** 外观全部由消费方的 CSS 模块提供：区域壳不认识面板与内容（I89 C2）。 */
export interface DockAreaClassNames {
  root: string;
  head: string;
  name: string;
  toggle: string;
  strip: string;
  divider: string;
  content: string;
}

export interface DockAreaProps {
  area: DockAreaName;
  /** 折叠是区域属性：折叠时只留条带，内容不卸载（I89 T3 / U13）。 */
  collapsed: boolean;
  classNames: DockAreaClassNames;
  labels: DockAreaLabels;
  onCollapsed: (collapsed: boolean) => void;
  children?: ReactNode;
}

/**
 * 停靠区域壳：栅格成员、区域头、折叠条带、区域内堆叠与滚动（I89 C2）。
 * 无内容即空区域：尺寸为零且不渲染装饰，但节点恒在，保证显式列位稳定（I89 L1b）。
 */
function DockAreaImpl({
  area,
  collapsed,
  classNames,
  labels,
  onCollapsed,
  children,
}: DockAreaProps) {
  const empty = Children.toArray(children).length === 0;

  return (
    <div
      className={classNames.root}
      data-dock-area-host="true"
      data-dock-area={area}
      data-dock-area-collapsed={collapsed ? "true" : "false"}
      data-dock-area-empty={empty ? "true" : "false"}
    >
      {empty ? null : collapsed ? (
        <button
          type="button"
          className={classNames.strip}
          aria-expanded={false}
          aria-label={labels.expand}
          onClick={() => onCollapsed(false)}
        >
          <span className={classNames.name}>{labels.name}</span>
        </button>
      ) : (
        <>
          <div className={classNames.head}>
            <span className={classNames.name}>{labels.name}</span>
            <Button
              type="text"
              size="small"
              className={classNames.toggle}
              icon={<MinusOutlined />}
              aria-label={labels.collapse}
              aria-expanded={true}
              onClick={() => onCollapsed(true)}
            />
          </div>
          <div className={classNames.divider} aria-hidden="true" />
        </>
      )}
      <div
        className={classNames.content}
        data-dock-collapsed={collapsed ? "true" : "false"}
      >
        {children}
      </div>
    </div>
  );
}

export const DockArea = memo(DockAreaImpl);
