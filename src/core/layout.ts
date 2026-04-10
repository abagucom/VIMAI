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

export interface SplitBoundary {
    index: number;
    direction: SplitDirection;
    area: Rect;
    container: Rect;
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
    static collectLeafIds(node: LayoutNode, output: number[]): void {
        if (node.type === 'TabGroup') {
            output.push(...node.panes);
            return;
        }

        this.collectLeafIds(node.first, output);
        this.collectLeafIds(node.second, output);
    }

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
        }

        const first = this.splitLeaf(node.first, targetPaneId, newPaneId, direction);
        if (first) {
            return { ...node, first };
        }

        const second = this.splitLeaf(node.second, targetPaneId, newPaneId, direction);
        return second ? { ...node, second } : null;
    }

    static addTab(node: LayoutNode, targetPaneId: number, newPaneId: number): LayoutNode | null {
        if (node.type === 'TabGroup') {
            if (!node.panes.includes(targetPaneId)) {
                return null;
            }

            return {
                ...node,
                panes: [...node.panes, newPaneId],
                active: node.panes.length,
            };
        }

        const first = this.addTab(node.first, targetPaneId, newPaneId);
        if (first) {
            return { ...node, first };
        }

        const second = this.addTab(node.second, targetPaneId, newPaneId);
        return second ? { ...node, second } : null;
    }

    static getTabGroup(node: LayoutNode, targetPaneId: number): number[] | null {
        if (node.type === 'TabGroup') {
            return node.panes.includes(targetPaneId) ? [...node.panes] : null;
        }

        return this.getTabGroup(node.first, targetPaneId) ?? this.getTabGroup(node.second, targetPaneId);
    }

    static activateTab(node: LayoutNode, targetPaneId: number): LayoutNode | null {
        if (node.type === 'TabGroup') {
            const index = node.panes.indexOf(targetPaneId);
            return index === -1 ? null : { ...node, active: index };
        }

        const first = this.activateTab(node.first, targetPaneId);
        if (first) {
            return { ...node, first };
        }

        const second = this.activateTab(node.second, targetPaneId);
        return second ? { ...node, second } : null;
    }

    static layoutContainsPane(node: LayoutNode, paneId: number): boolean {
        if (node.type === 'TabGroup') {
            return node.panes.includes(paneId);
        }

        return this.layoutContainsPane(node.first, paneId) || this.layoutContainsPane(node.second, paneId);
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
        }

        const first = this.removeLeaf(node.first, targetPaneId);
        if (first === 'empty') return node.second;
        if (first) return { ...node, first };

        const second = this.removeLeaf(node.second, targetPaneId);
        if (second === 'empty') return node.first;
        if (second) return { ...node, second };

        return null;
    }

    static collectSplitBoundaries(node: LayoutNode, area: Rect): SplitBoundary[] {
        const boundaries: SplitBoundary[] = [];
        const indexRef = { value: 0 };
        this.collectSplitBoundariesInner(node, area, boundaries, indexRef);
        return boundaries;
    }

    static setSplitRatioByIndex(node: LayoutNode, targetIndex: number, ratio: number): LayoutNode | null {
        const indexRef = { value: 0 };
        return this.setSplitRatioInner(node, targetIndex, clampRatio(ratio), indexRef);
    }

    static resizeFocusedWidthInLayout(node: LayoutNode, paneId: number, step: number): LayoutNode | null {
        if (node.type === 'TabGroup') {
            return null;
        }

        const firstContains = this.layoutContainsPane(node.first, paneId);
        const secondContains = this.layoutContainsPane(node.second, paneId);

        if (firstContains) {
            const resizedChild = this.resizeFocusedWidthInLayout(node.first, paneId, step);
            if (resizedChild) {
                return { ...node, first: resizedChild };
            }

            if (node.direction === SplitDirection.Vertical) {
                const nextRatio = clampRatio(node.ratio + step);
                if (nextRatio !== node.ratio) {
                    const growthFactor = nextRatio / node.ratio;
                    return {
                        ...node,
                        ratio: nextRatio,
                        first: this.compensateLeftSideFixed(node.first, paneId, growthFactor),
                    };
                }
            }
        } else if (secondContains) {
            const resizedChild = this.resizeFocusedWidthInLayout(node.second, paneId, step);
            if (resizedChild) {
                return { ...node, second: resizedChild };
            }

            if (node.direction === SplitDirection.Vertical) {
                const nextRatio = clampRatio(node.ratio - step);
                if (nextRatio !== node.ratio) {
                    const oldSecondRatio = 1.0 - node.ratio;
                    const nextSecondRatio = 1.0 - nextRatio;
                    const growthFactor = nextSecondRatio / oldSecondRatio;
                    return {
                        ...node,
                        ratio: nextRatio,
                        second: this.compensateLeftSideFixed(node.second, paneId, growthFactor),
                    };
                }
            }
        }

        return null;
    }

    static resizeFocusedHeightInLayout(node: LayoutNode, paneId: number, step: number): LayoutNode | null {
        if (node.type === 'TabGroup') {
            return null;
        }

        const firstContains = this.layoutContainsPane(node.first, paneId);
        const secondContains = this.layoutContainsPane(node.second, paneId);

        if (firstContains) {
            const resizedChild = this.resizeFocusedHeightInLayout(node.first, paneId, step);
            if (resizedChild) {
                return { ...node, first: resizedChild };
            }

            if (node.direction === SplitDirection.Horizontal) {
                const nextRatio = clampRatio(node.ratio + step);
                if (nextRatio !== node.ratio) {
                    const growthFactor = nextRatio / node.ratio;
                    return {
                        ...node,
                        ratio: nextRatio,
                        first: this.compensateTopSideFixed(node.first, paneId, growthFactor),
                    };
                }
            }
        } else if (secondContains) {
            const resizedChild = this.resizeFocusedHeightInLayout(node.second, paneId, step);
            if (resizedChild) {
                return { ...node, second: resizedChild };
            }

            if (node.direction === SplitDirection.Horizontal) {
                const nextRatio = clampRatio(node.ratio - step);
                if (nextRatio !== node.ratio) {
                    const oldSecondRatio = 1.0 - node.ratio;
                    const nextSecondRatio = 1.0 - nextRatio;
                    const growthFactor = nextSecondRatio / oldSecondRatio;
                    return {
                        ...node,
                        ratio: nextRatio,
                        second: this.compensateTopSideFixed(node.second, paneId, growthFactor),
                    };
                }
            }
        }

        return null;
    }

    static computeLayoutRects(node: LayoutNode, area: Rect, output: Array<[number, Rect]>) {
        if (node.type === 'TabGroup') {
            const paneId = node.panes[node.active];
            if (paneId !== undefined) {
                output.push([paneId, area]);
            }
            return;
        }

        const ratio = clampRatio(node.ratio);
        if (node.direction === SplitDirection.Vertical) {
            const leftWidth = Math.round(area.width * ratio);
            const rightWidth = Math.max(0, area.width - leftWidth);
            this.computeLayoutRects(node.first, { ...area, width: leftWidth }, output);
            this.computeLayoutRects(node.second, { ...area, x: area.x + leftWidth, width: rightWidth }, output);
            return;
        }

        const topHeight = Math.round(area.height * ratio);
        const bottomHeight = Math.max(0, area.height - topHeight);
        this.computeLayoutRects(node.first, { ...area, height: topHeight }, output);
        this.computeLayoutRects(node.second, { ...area, y: area.y + topHeight, height: bottomHeight }, output);
    }

    private static collectSplitBoundariesInner(
        node: LayoutNode,
        area: Rect,
        output: SplitBoundary[],
        indexRef: { value: number }
    ): void {
        if (node.type === 'TabGroup') {
            return;
        }

        const currentIndex = indexRef.value;
        indexRef.value += 1;

        if (node.direction === SplitDirection.Vertical) {
            const leftWidth = Math.round(area.width * clampRatio(node.ratio));
            const rightWidth = Math.max(0, area.width - leftWidth);
            const splitX = area.x + leftWidth;
            output.push({
                index: currentIndex,
                direction: node.direction,
                area: { x: Math.max(area.x, splitX - 1), y: area.y, width: 3, height: area.height },
                container: area,
            });
            this.collectSplitBoundariesInner(node.first, { ...area, width: leftWidth }, output, indexRef);
            this.collectSplitBoundariesInner(node.second, { ...area, x: area.x + leftWidth, width: rightWidth }, output, indexRef);
            return;
        }

        const topHeight = Math.round(area.height * clampRatio(node.ratio));
        const bottomHeight = Math.max(0, area.height - topHeight);
        const splitY = area.y + topHeight;
        output.push({
            index: currentIndex,
            direction: node.direction,
            area: { x: area.x, y: Math.max(area.y, splitY - 1), width: area.width, height: 3 },
            container: area,
        });
        this.collectSplitBoundariesInner(node.first, { ...area, height: topHeight }, output, indexRef);
        this.collectSplitBoundariesInner(node.second, { ...area, y: area.y + topHeight, height: bottomHeight }, output, indexRef);
    }

    private static setSplitRatioInner(
        node: LayoutNode,
        targetIndex: number,
        ratio: number,
        indexRef: { value: number }
    ): LayoutNode | null {
        if (node.type === 'TabGroup') {
            return null;
        }

        const currentIndex = indexRef.value;
        indexRef.value += 1;
        if (currentIndex === targetIndex) {
            return { ...node, ratio };
        }

        const first = this.setSplitRatioInner(node.first, targetIndex, ratio, indexRef);
        if (first) {
            return { ...node, first };
        }

        const second = this.setSplitRatioInner(node.second, targetIndex, ratio, indexRef);
        return second ? { ...node, second } : null;
    }

    private static compensateLeftSideFixed(node: LayoutNode, paneId: number, growthFactor: number): LayoutNode {
        if (Math.abs(growthFactor - 1.0) < 1e-6 || node.type === 'TabGroup') {
            return node;
        }

        if (node.direction === SplitDirection.Vertical) {
            if (this.layoutContainsPane(node.second, paneId)) {
                const nextRatio = clampRatio(node.ratio / growthFactor);
                const secondGrowth = growthFactor * (1.0 - nextRatio) / (1.0 - node.ratio);
                return {
                    ...node,
                    ratio: nextRatio,
                    second: this.compensateLeftSideFixed(node.second, paneId, secondGrowth),
                };
            }

            if (this.layoutContainsPane(node.first, paneId)) {
                return {
                    ...node,
                    first: this.compensateLeftSideFixed(node.first, paneId, growthFactor),
                };
            }

            return node;
        }

        return {
            ...node,
            first: this.compensateLeftSideFixed(node.first, paneId, growthFactor),
            second: this.compensateLeftSideFixed(node.second, paneId, growthFactor),
        };
    }

    private static compensateTopSideFixed(node: LayoutNode, paneId: number, growthFactor: number): LayoutNode {
        if (Math.abs(growthFactor - 1.0) < 1e-6 || node.type === 'TabGroup') {
            return node;
        }

        if (node.direction === SplitDirection.Horizontal) {
            if (this.layoutContainsPane(node.second, paneId)) {
                const nextRatio = clampRatio(node.ratio / growthFactor);
                const secondGrowth = growthFactor * (1.0 - nextRatio) / (1.0 - node.ratio);
                return {
                    ...node,
                    ratio: nextRatio,
                    second: this.compensateTopSideFixed(node.second, paneId, secondGrowth),
                };
            }

            if (this.layoutContainsPane(node.first, paneId)) {
                return {
                    ...node,
                    first: this.compensateTopSideFixed(node.first, paneId, growthFactor),
                };
            }

            return node;
        }

        return {
            ...node,
            first: this.compensateTopSideFixed(node.first, paneId, growthFactor),
            second: this.compensateTopSideFixed(node.second, paneId, growthFactor),
        };
    }
}
