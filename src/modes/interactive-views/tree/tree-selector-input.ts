import { getKeybindings } from "@earendil-works/vimai-tui";
import type { FilterMode, FlatNode } from "../../../interactive-selectors-tree/tree-selector-types.js";

export function handleTreeListInput(
	keyData: string,
	state: {
		selectedIndex: number;
		filteredNodes: FlatNode[];
		searchQuery: string;
		filterMode: FilterMode;
		foldedNodes: Set<string>;
		showLabelTimestamps: boolean;
		maxVisibleLines: number;
		visibleParentMap: Map<string, string | null>;
		visibleChildrenMap: Map<string | null, string[]>;
		onSelect?: (entryId: string) => void;
		onCancel?: () => void;
		onLabelEdit?: (entryId: string, currentLabel: string | undefined) => void;
		applyFilter: () => void;
	},
): void {
	const kb = getKeybindings();
	if (kb.matches(keyData, "tui.select.up")) {
		state.selectedIndex = state.selectedIndex === 0 ? state.filteredNodes.length - 1 : state.selectedIndex - 1;
	} else if (kb.matches(keyData, "tui.select.down")) {
		state.selectedIndex = state.selectedIndex === state.filteredNodes.length - 1 ? 0 : state.selectedIndex + 1;
	} else if (kb.matches(keyData, "app.tree.foldOrUp")) {
		const currentId = state.filteredNodes[state.selectedIndex]?.node.entry.id;
		if (currentId && isFoldableNode(currentId, state.visibleParentMap, state.visibleChildrenMap) && !state.foldedNodes.has(currentId)) {
			state.foldedNodes.add(currentId);
			state.applyFilter();
		} else {
			state.selectedIndex = findBranchSegmentStart("up", state);
		}
	} else if (kb.matches(keyData, "app.tree.unfoldOrDown")) {
		const currentId = state.filteredNodes[state.selectedIndex]?.node.entry.id;
		if (currentId && state.foldedNodes.has(currentId)) {
			state.foldedNodes.delete(currentId);
			state.applyFilter();
		} else {
			state.selectedIndex = findBranchSegmentStart("down", state);
		}
	} else if (kb.matches(keyData, "tui.editor.cursorLeft") || kb.matches(keyData, "tui.select.pageUp")) {
		state.selectedIndex = Math.max(0, state.selectedIndex - state.maxVisibleLines);
	} else if (kb.matches(keyData, "tui.editor.cursorRight") || kb.matches(keyData, "tui.select.pageDown")) {
		state.selectedIndex = Math.min(state.filteredNodes.length - 1, state.selectedIndex + state.maxVisibleLines);
	} else if (kb.matches(keyData, "tui.select.confirm")) {
		const selected = state.filteredNodes[state.selectedIndex];
		if (selected && state.onSelect) {
			state.onSelect(selected.node.entry.id);
		}
	} else if (kb.matches(keyData, "tui.select.cancel")) {
		if (state.searchQuery) {
			state.searchQuery = "";
			state.foldedNodes.clear();
			state.applyFilter();
		} else {
			state.onCancel?.();
		}
	} else if (kb.matches(keyData, "app.tree.filter.default")) {
		state.filterMode = "default";
		state.foldedNodes.clear();
		state.applyFilter();
	} else if (kb.matches(keyData, "app.tree.filter.noTools")) {
		state.filterMode = state.filterMode === "no-tools" ? "default" : "no-tools";
		state.foldedNodes.clear();
		state.applyFilter();
	} else if (kb.matches(keyData, "app.tree.filter.userOnly")) {
		state.filterMode = state.filterMode === "user-only" ? "default" : "user-only";
		state.foldedNodes.clear();
		state.applyFilter();
	} else if (kb.matches(keyData, "app.tree.filter.labeledOnly")) {
		state.filterMode = state.filterMode === "labeled-only" ? "default" : "labeled-only";
		state.foldedNodes.clear();
		state.applyFilter();
	} else if (kb.matches(keyData, "app.tree.filter.all")) {
		state.filterMode = state.filterMode === "all" ? "default" : "all";
		state.foldedNodes.clear();
		state.applyFilter();
	} else if (kb.matches(keyData, "app.tree.filter.cycleBackward")) {
		const modes: FilterMode[] = ["default", "no-tools", "user-only", "labeled-only", "all"];
		const currentIndex = modes.indexOf(state.filterMode);
		state.filterMode = modes[(currentIndex - 1 + modes.length) % modes.length];
		state.foldedNodes.clear();
		state.applyFilter();
	} else if (kb.matches(keyData, "app.tree.filter.cycleForward")) {
		const modes: FilterMode[] = ["default", "no-tools", "user-only", "labeled-only", "all"];
		const currentIndex = modes.indexOf(state.filterMode);
		state.filterMode = modes[(currentIndex + 1) % modes.length];
		state.foldedNodes.clear();
		state.applyFilter();
	} else if (kb.matches(keyData, "tui.editor.deleteCharBackward")) {
		if (state.searchQuery.length > 0) {
			state.searchQuery = state.searchQuery.slice(0, -1);
			state.foldedNodes.clear();
			state.applyFilter();
		}
	} else if (kb.matches(keyData, "app.tree.editLabel")) {
		const selected = state.filteredNodes[state.selectedIndex];
		if (selected && state.onLabelEdit) {
			state.onLabelEdit(selected.node.entry.id, selected.node.label);
		}
	} else if (kb.matches(keyData, "app.tree.toggleLabelTimestamp")) {
		state.showLabelTimestamps = !state.showLabelTimestamps;
	} else {
		const hasControlChars = [...keyData].some((ch) => {
			const code = ch.charCodeAt(0);
			return code < 32 || code === 0x7f || (code >= 0x80 && code <= 0x9f);
		});
		if (!hasControlChars && keyData.length > 0) {
			state.searchQuery += keyData;
			state.foldedNodes.clear();
			state.applyFilter();
		}
	}
}

export function isFoldableNode(
	entryId: string,
	visibleParentMap: Map<string, string | null>,
	visibleChildrenMap: Map<string | null, string[]>,
): boolean {
	const children = visibleChildrenMap.get(entryId);
	if (!children || children.length === 0) return false;
	const parentId = visibleParentMap.get(entryId);
	if (parentId === null || parentId === undefined) return true;
	const siblings = visibleChildrenMap.get(parentId);
	return siblings !== undefined && siblings.length > 1;
}

export function findBranchSegmentStart(
	direction: "up" | "down",
	state: {
		selectedIndex: number;
		filteredNodes: FlatNode[];
		visibleParentMap: Map<string, string | null>;
		visibleChildrenMap: Map<string | null, string[]>;
	},
): number {
	const selectedId = state.filteredNodes[state.selectedIndex]?.node.entry.id;
	if (!selectedId) return state.selectedIndex;

	const indexByEntryId = new Map(state.filteredNodes.map((node, i) => [node.node.entry.id, i]));
	let currentId: string = selectedId;
	if (direction === "down") {
		while (true) {
			const children: string[] = state.visibleChildrenMap.get(currentId) ?? [];
			if (children.length === 0) return indexByEntryId.get(currentId)!;
			if (children.length > 1) return indexByEntryId.get(children[0])!;
			currentId = children[0];
		}
	}

	while (true) {
		const parentId: string | null = state.visibleParentMap.get(currentId) ?? null;
		if (parentId === null) return indexByEntryId.get(currentId)!;
		const children = state.visibleChildrenMap.get(parentId) ?? [];
		if (children.length > 1) {
			const segmentStart = indexByEntryId.get(currentId)!;
			if (segmentStart < state.selectedIndex) return segmentStart;
		}
		currentId = parentId;
	}
}
