export type SplitDirection = 'vertical' | 'horizontal'

export type PaneNode = {
    type: 'pane'
    paneId: string
    hidden?: boolean
}

export type SplitNode = {
    type: 'split'
    direction: SplitDirection
    ratio: number
    first: LayoutNode
    second: LayoutNode
}

export type LayoutNode = PaneNode | SplitNode

export function cloneLayout(node: LayoutNode): LayoutNode {
    if (node.type === 'pane') {
        return { ...node }
    }

    return {
        type: 'split',
        direction: node.direction,
        ratio: node.ratio,
        first: cloneLayout(node.first),
        second: cloneLayout(node.second)
    }
}

export function splitPane(
    node: LayoutNode,
    targetPaneId: string,
    direction: SplitDirection,
    newPaneId: string
): LayoutNode {
    if (node.type === 'pane') {
        if (node.paneId !== targetPaneId) {
            return { ...node }
        }

        return {
            type: 'split',
            direction,
            ratio: 0.5,
            first: { type: 'pane', paneId: node.paneId, hidden: false },
            second: { type: 'pane', paneId: newPaneId, hidden: false }
        }
    }

    return {
        ...node,
        first: splitPane(node.first, targetPaneId, direction, newPaneId),
        second: splitPane(node.second, targetPaneId, direction, newPaneId)
    }
}

export function setPaneHidden(node: LayoutNode, paneId: string, hidden: boolean): LayoutNode {
    if (node.type === 'pane') {
        if (node.paneId !== paneId) {
            return { ...node }
        }

        return {
            ...node,
            hidden
        }
    }

    return {
        ...node,
        first: setPaneHidden(node.first, paneId, hidden),
        second: setPaneHidden(node.second, paneId, hidden)
    }
}

export function closePane(node: LayoutNode, paneId: string): LayoutNode | null {
    if (node.type === 'pane') {
        if (node.paneId !== paneId) {
            return { ...node }
        }
        return null
    }

    const nextFirst = closePane(node.first, paneId)
    const nextSecond = closePane(node.second, paneId)

    if (!nextFirst && !nextSecond) {
        return null
    }

    if (!nextFirst) {
        if (!nextSecond) {
            return null
        }
        return cloneLayout(nextSecond)
    }

    if (!nextSecond) {
        return cloneLayout(nextFirst)
    }

    return {
        ...node,
        first: nextFirst,
        second: nextSecond
    }
}

export function updateSplitRatio(
    node: LayoutNode,
    splitPath: number[],
    ratio: number,
    index = 0
): LayoutNode {
    if (node.type === 'pane') {
        return { ...node }
    }

    if (index === splitPath.length) {
        return {
            ...node,
            ratio
        }
    }

    const next = splitPath[index]
    return {
        ...node,
        first: next === 0 ? updateSplitRatio(node.first, splitPath, ratio, index + 1) : cloneLayout(node.first),
        second:
            next === 1 ? updateSplitRatio(node.second, splitPath, ratio, index + 1) : cloneLayout(node.second)
    }
}

export function collectVisiblePanes(node: LayoutNode, output: string[] = []): string[] {
    if (node.type === 'pane') {
        if (!node.hidden) {
            output.push(node.paneId)
        }
        return output
    }

    collectVisiblePanes(node.first, output)
    collectVisiblePanes(node.second, output)
    return output
}
