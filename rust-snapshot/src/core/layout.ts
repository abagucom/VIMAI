export enum SplitDirection {
    Horizontal = 'Horizontal',
    Vertical = 'Vertical',
}

export interface Rect {
    x: number;
    y: number;
    width: number;
    height: number;
}

export type LayoutNode =
    | { type: 'TabGroup'; active: number; panes: number[] }
    | { type: 'Split'; direction: SplitDirection; ratio: number; first: LayoutNode; second: LayoutNode };

export const DEFAULT_SPLIT_RATIO = 0.5;
export const MIN_RATIO = 0.1;
export const MAX_RATIO = 0.85;

export function clampRatio(value: number): number {
    return Math.max(MIN_RATIO, Math.min(MAX_RATIO, value));
}

export class LayoutManager {
    static splitLeaf(node: LayoutNode, targetPaneId: number, newPaneId: number, direction: SplitDirection): LayoutNode | null {
        if (node.type === 'TabGroup') {
            if (node.panes.includes(targetPaneId)) {
                return {
                    type: 'Split',
                    direction,
                    ratio: DEFAULT_SPLIT_RATIO,
                    first: { ...node },
                    second: { type: 'TabGroup', active: 0, panes: [newPaneId] }
                };
            }
            return null;
        } else {
            const first = this.splitLeaf(node.first, targetPaneId, newPaneId, direction);
            if (first) {
                return { ...node, first };
            }
            const second = this.splitLeaf(node.second, targetPaneId, newPaneId, direction);
            if (second) {
                return { ...node, second };
            }
            return null;
        }
    }

    static removeLeaf(node: LayoutNode, targetPaneId: number): LayoutNode | null | 'empty' {
        if (node.type === 'TabGroup') {
            const index = node.panes.indexOf(targetPaneId);
            if (index !== -1) {
                const newPanes = [...node.panes];
                newPanes.splice(index, 1);
                if (newPanes.length === 0) return 'empty';

                let newActive = node.active;
                if (index < node.active) {
                    newActive--;
                } else if (newActive >= newPanes.length) {
                    newActive = newPanes.length - 1;
                }
                return { ...node, panes: newPanes, active: newActive };
            }
            return null;
        } else {
            const first = this.removeLeaf(node.first, targetPaneId);
            if (first === 'empty') return node.second;
            if (first) return { ...node, first };

            const second = this.removeLeaf(node.second, targetPaneId);
            if (second === 'empty') return node.first;
            if (second) return { ...node, second };

            return null;
        }
    }

    static computeLayoutRects(node: LayoutNode, area: Rect, output: Array<[number, Rect]>) {
        if (node.type === 'TabGroup') {
            const paneId = node.panes[node.active];
            if (paneId !== undefined) {
                output.push([paneId, area]);
            }
        } else {
            const ratio = clampRatio(node.ratio);
            if (node.direction === SplitDirection.Vertical) {
                const leftWidth = Math.round(area.width * ratio);
                const rightWidth = Math.max(0, area.width - leftWidth);
                this.computeLayoutRects(node.first, { ...area, width: leftWidth }, output);
                this.computeLayoutRects(node.second, { ...area, x: area.x + leftWidth, width: rightWidth }, output);
            } else {
                const topHeight = Math.round(area.height * ratio);
                const bottomHeight = Math.max(0, area.height - topHeight);
                this.computeLayoutRects(node.first, { ...area, height: topHeight }, output);
                this.computeLayoutRects(node.second, { ...area, y: area.y + topHeight, height: bottomHeight }, output);
            }
        }
    }
}
