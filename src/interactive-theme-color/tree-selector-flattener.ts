import type { SessionTreeNode } from "../interactive-selectors-tree/tree-selector-types.js";
import { extractContent, hasTextContent } from "../modes/interactive-views/tree/tree-selector-renderer.js";
import type { FilterMode, FlatNode, GutterInfo, ToolCallInfo } from "../interactive-selectors-tree/tree-selector-types.js";

export function flattenTree(
	roots: SessionTreeNode[],
	currentLeafId: string | null,
	toolCallMap: Map<string, ToolCallInfo>,
): { flatNodes: FlatNode[]; multipleRoots: boolean } {
	const result: FlatNode[] = [];
	toolCallMap.clear();

	type StackItem = [SessionTreeNode, number, boolean, boolean, boolean, GutterInfo[], boolean];
	const stack: StackItem[] = [];

	const containsActive = new Map<SessionTreeNode, boolean>();
	const leafId = currentLeafId;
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
			let has = leafId !== null && node.entry.id === leafId;
			for (const child of node.children) {
				if (containsActive.get(child)) has = true;
			}
			containsActive.set(node, has);
		}
	}

	const multipleRoots = roots.length > 1;
	const orderedRoots = [...roots].sort((a, b) => Number(containsActive.get(b)) - Number(containsActive.get(a)));
	for (let i = orderedRoots.length - 1; i >= 0; i--) {
		const isLast = i === orderedRoots.length - 1;
		stack.push([orderedRoots[i], multipleRoots ? 1 : 0, multipleRoots, multipleRoots, isLast, [], multipleRoots]);
	}

	while (stack.length > 0) {
		const [node, indent, justBranched, showConnector, isLast, gutters, isVirtualRootChild] = stack.pop()!;

		const entry = node.entry;
		if (entry.type === "message" && entry.message.role === "assistant") {
			const content = (entry.message as { content?: unknown }).content;
			if (Array.isArray(content)) {
				for (const block of content) {
					if (typeof block === "object" && block !== null && "type" in block && block.type === "toolCall") {
						const tc = block as { id: string; name: string; arguments: Record<string, unknown> };
						toolCallMap.set(tc.id, { name: tc.name, args: tc.arguments });
					}
				}
			}
		}

		result.push({
			node,
			indent,
			showConnector,
			isLast,
			gutters,
			isVirtualRootChild,
		});

		const children = node.children;
		const multipleChildren = children.length > 1;

		const orderedChildren = (() => {
			const prioritized: SessionTreeNode[] = [];
			const rest: SessionTreeNode[] = [];
			for (const child of children) {
				if (containsActive.get(child)) prioritized.push(child);
				else rest.push(child);
			}
			return [...prioritized, ...rest];
		})();

		let childIndent: number;
		if (multipleChildren) {
			childIndent = indent + 1;
		} else if (justBranched && indent > 0) {
			childIndent = indent + 1;
		} else {
			childIndent = indent;
		}

		const connectorDisplayed = showConnector && !isVirtualRootChild;
		const currentDisplayIndent = multipleRoots ? Math.max(0, indent - 1) : indent;
		const connectorPosition = Math.max(0, currentDisplayIndent - 1);
		const childGutters: GutterInfo[] = connectorDisplayed
			? [...gutters, { position: connectorPosition, show: !isLast }]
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

	return { flatNodes: result, multipleRoots };
}

export function getSearchableText(node: SessionTreeNode): string {
	const entry = node.entry;
	if (node.label) return `${node.label} ${node.entry.type}`;

	switch (entry.type) {
		case "message": {
			const msg = entry.message;
			if (msg.role === "user" || msg.role === "assistant") {
				return extractContent((msg as { content?: unknown }).content);
			}
			return msg.role;
		}
		case "custom_message":
			return typeof entry.content === "string"
				? entry.content
				: entry.content
						.filter((c: unknown): c is { type: "text"; text: string } => typeof c === "object" && c !== null && (c as { type?: string }).type === "text")
						.map((c: { text: string }) => c.text)
						.join("");
		case "branch_summary":
			return entry.summary;
		case "session_info":
			return entry.name ?? "";
		default:
			return entry.type;
	}
}

export function filterFlatNodes(
	flatNodes: FlatNode[],
	currentLeafId: string | null,
	filterMode: FilterMode,
	searchQuery: string,
	foldedNodes: Set<string>,
): FlatNode[] {
	const searchTokens = searchQuery.toLowerCase().split(/\s+/).filter(Boolean);

	let filtered = flatNodes.filter((flatNode) => {
		const entry = flatNode.node.entry;
		const isCurrentLeaf = entry.id === currentLeafId;

		if (entry.type === "message" && entry.message.role === "assistant" && !isCurrentLeaf) {
			const msg = entry.message as { stopReason?: string; content?: unknown };
			const hasText = hasTextContent(msg.content);
			const isErrorOrAborted = msg.stopReason && msg.stopReason !== "stop" && msg.stopReason !== "toolUse";
			if (!hasText && !isErrorOrAborted) return false;
		}

		const isSettingsEntry =
			entry.type === "label" ||
			entry.type === "custom" ||
			entry.type === "model_change" ||
			entry.type === "thinking_level_change" ||
			entry.type === "session_info";

		let passesFilter = true;
		switch (filterMode) {
			case "user-only":
				passesFilter = entry.type === "message" && entry.message.role === "user";
				break;
			case "no-tools":
				passesFilter = !isSettingsEntry && !(entry.type === "message" && entry.message.role === "toolResult");
				break;
			case "labeled-only":
				passesFilter = flatNode.node.label !== undefined;
				break;
			case "all":
				passesFilter = true;
				break;
			default:
				passesFilter = !isSettingsEntry;
				break;
		}

		if (!passesFilter) return false;

		if (searchTokens.length > 0) {
			const nodeText = getSearchableText(flatNode.node).toLowerCase();
			return searchTokens.every((token) => nodeText.includes(token));
		}

		return true;
	});

	if (foldedNodes.size > 0) {
		const skipSet = new Set<string>();
		for (const flatNode of flatNodes) {
			const { id, parentId } = flatNode.node.entry;
			if (parentId != null && (foldedNodes.has(parentId) || skipSet.has(parentId))) {
				skipSet.add(id);
			}
		}
		filtered = filtered.filter((flatNode) => !skipSet.has(flatNode.node.entry.id));
	}

	return filtered;
}
