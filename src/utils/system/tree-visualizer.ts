import { SessionTreeNode } from '../../core/session-manager/session-manager.js';

export interface GutterInfo {
    position: number;
    show: boolean;
}

export interface FlatNode {
    node: SessionTreeNode;
    indent: number;
    showConnector: boolean;
    isLast: boolean;
    gutters: GutterInfo[];
    isVirtualRootChild: boolean;
    prefix: string; // Precomputed ASCII prefix for rendering
}

export function flattenSessionTree(roots: SessionTreeNode[], currentLeafId: string | null): FlatNode[] {
    const result: FlatNode[] = [];
    const containsActive = new Map<SessionTreeNode, boolean>();

    {
        const allNodes: SessionTreeNode[] = [];
        const preOrderStack: SessionTreeNode[] = [...roots];
        while (preOrderStack.length > 0) {
            const node = preOrderStack.pop()!;
            allNodes.push(node);
            for (let i = node.children.length - 1; i >= 0; i--) {
                preOrderStack.push(node.children[i]);
            }
        }
        for (let i = allNodes.length - 1; i >= 0; i--) {
            const node = allNodes[i];
            let has = currentLeafId !== null && node.entry.id === currentLeafId;
            for (const child of node.children) {
                if (containsActive.get(child)) {
                    has = true;
                }
            }
            containsActive.set(node, has);
        }
    }

    const multipleRoots = roots.length > 1;
    type StackItem = [SessionTreeNode, number, boolean, boolean, boolean, GutterInfo[], boolean];
    const stack: StackItem[] = [];

    const orderedRoots = [...roots].sort((a, b) => Number(containsActive.get(b)) - Number(containsActive.get(a)));
    for (let i = orderedRoots.length - 1; i >= 0; i--) {
        const isLast = i === orderedRoots.length - 1;
        stack.push([orderedRoots[i], multipleRoots ? 1 : 0, multipleRoots, multipleRoots, isLast, [], multipleRoots]);
    }

    while (stack.length > 0) {
        const [node, indent, justBranched, showConnector, isLast, gutters, isVirtualRootChild] = stack.pop()!;

        // Build prefix
        const displayIndent = multipleRoots ? Math.max(0, indent - 1) : indent;
        const connector = showConnector && !isVirtualRootChild ? (isLast ? "└─ " : "├─ ") : "";
        const connectorPosition = connector ? displayIndent - 1 : -1;
        const totalChars = displayIndent * 3;
        const prefixChars: string[] = [];

        for (let i = 0; i < totalChars; i++) {
            const level = Math.floor(i / 3);
            const posInLevel = i % 3;

            const gutter = gutters.find((g) => g.position === level);
            if (gutter) {
                if (posInLevel === 0) {
                    prefixChars.push(gutter.show ? "│" : " ");
                } else {
                    prefixChars.push(" ");
                }
            } else if (connector && level === connectorPosition) {
                if (posInLevel === 0) {
                    prefixChars.push(isLast ? "└" : "├");
                } else if (posInLevel === 1) {
                    prefixChars.push("─");
                } else {
                    prefixChars.push(" ");
                }
            } else {
                prefixChars.push(" ");
            }
        }
        const prefix = prefixChars.join("");

        result.push({ node, indent, showConnector, isLast, gutters, isVirtualRootChild, prefix });

        const children = node.children;
        const multipleChildren = children.length > 1;

        const prioritized: SessionTreeNode[] = [];
        const rest: SessionTreeNode[] = [];
        for (const child of children) {
            if (containsActive.get(child)) prioritized.push(child);
            else rest.push(child);
        }
        const orderedChildren = [...prioritized, ...rest];

        let childIndent: number;
        if (multipleChildren) childIndent = indent + 1;
        else if (justBranched && indent > 0) childIndent = indent + 1;
        else childIndent = indent;

        const connectorDisplayed = showConnector && !isVirtualRootChild;
        const currentDisplayIndent = multipleRoots ? Math.max(0, indent - 1) : indent;
        const connPos = Math.max(0, currentDisplayIndent - 1);
        const childGutters: GutterInfo[] = connectorDisplayed
            ? [...gutters, { position: connPos, show: !isLast }]
            : gutters;

        for (let i = orderedChildren.length - 1; i >= 0; i--) {
            const childIsLast = i === orderedChildren.length - 1;
            stack.push([
                orderedChildren[i],
                childIndent,
                multipleChildren,
                multipleChildren,
                childIsLast,
                childGutters,
                false,
            ]);
        }
    }

    return result;
}
