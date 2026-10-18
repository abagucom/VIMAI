import type { Component } from "@earendil-works/vimai-tui";
import { truncateToWidth } from "@earendil-works/vimai-tui";
import type { SessionTreeNode } from "../../../interactive-selectors-tree/tree-selector-types.js";
import { theme } from "../../../interactive-theme-color/theme.js";
import { filterFlatNodes, flattenTree } from "../../../interactive-theme-color/tree-selector-flattener.js";
import { handleTreeListInput } from "./tree-selector-input.js";
import { formatLabelTimestamp, getEntryDisplayText } from "./tree-selector-renderer.js";
import type { FilterMode, FlatNode, ToolCallInfo } from "../../../interactive-selectors-tree/tree-selector-types.js";

export class TreeList implements Component {
	private flatNodes: FlatNode[] = [];
	private filteredNodes: FlatNode[] = [];
	private selectedIndex = 0;
	private currentLeafId: string | null;
	private maxVisibleLines: number;
	private filterMode: FilterMode = "default";
	private searchQuery = "";
	private toolCallMap: Map<string, ToolCallInfo> = new Map();
	private showLabelTimestamps = false;
	private activePathIds: Set<string> = new Set();
	private visibleParentMap: Map<string, string | null> = new Map();
	private visibleChildrenMap: Map<string | null, string[]> = new Map();
	private lastSelectedId: string | null = null;
	private foldedNodes: Set<string> = new Set();

	public onSelect?: (entryId: string) => void;
	public onCancel?: () => void;
	public onLabelEdit?: (entryId: string, currentLabel: string | undefined) => void;

	constructor(
		tree: SessionTreeNode[],
		currentLeafId: string | null,
		maxVisibleLines: number,
		initialSelectedId?: string,
		initialFilterMode?: FilterMode,
	) {
		this.currentLeafId = currentLeafId;
		this.maxVisibleLines = maxVisibleLines;
		this.filterMode = initialFilterMode ?? "default";
		const { flatNodes } = flattenTree(tree, currentLeafId, this.toolCallMap);
		this.flatNodes = flatNodes;
		this.buildActivePath();
		this.applyFilter();

		const targetId = initialSelectedId ?? currentLeafId;
		this.selectedIndex = this.findNearestVisibleIndex(targetId);
		this.lastSelectedId = this.filteredNodes[this.selectedIndex]?.node.entry.id ?? null;
	}

	private findNearestVisibleIndex(entryId: string | null): number {
		if (this.filteredNodes.length === 0) return 0;
		const entryMap = new Map<string, FlatNode>();
		for (const flatNode of this.flatNodes) {
			entryMap.set(flatNode.node.entry.id, flatNode);
		}
		const visibleIdToIndex = new Map<string, number>(this.filteredNodes.map((node, i) => [node.node.entry.id, i]));
		let currentId = entryId;
		while (currentId !== null) {
			const index = visibleIdToIndex.get(currentId);
			if (index !== undefined) return index;
			const node = entryMap.get(currentId);
			if (!node) break;
			currentId = node.node.entry.parentId ?? null;
		}
		return this.filteredNodes.length - 1;
	}

	private buildActivePath(): void {
		this.activePathIds.clear();
		if (!this.currentLeafId) return;
		const entryMap = new Map<string, FlatNode>();
		for (const flatNode of this.flatNodes) {
			entryMap.set(flatNode.node.entry.id, flatNode);
		}
		let currentId: string | null = this.currentLeafId;
		while (currentId) {
			this.activePathIds.add(currentId);
			const node = entryMap.get(currentId);
			if (!node) break;
			currentId = node.node.entry.parentId ?? null;
		}
	}

	private applyFilter(): void {
		if (this.filteredNodes.length > 0) {
			this.lastSelectedId = this.filteredNodes[this.selectedIndex]?.node.entry.id ?? this.lastSelectedId;
		}
		this.filteredNodes = filterFlatNodes(
			this.flatNodes,
			this.currentLeafId,
			this.filterMode,
			this.searchQuery,
			this.foldedNodes,
		);

		if (this.lastSelectedId) {
			this.selectedIndex = this.findNearestVisibleIndex(this.lastSelectedId);
		} else if (this.selectedIndex >= this.filteredNodes.length) {
			this.selectedIndex = Math.max(0, this.filteredNodes.length - 1);
		}
		if (this.filteredNodes.length > 0) {
			this.lastSelectedId = this.filteredNodes[this.selectedIndex]?.node.entry.id ?? this.lastSelectedId;
		}
	}

	invalidate(): void {}

	getSearchQuery(): string {
		return this.searchQuery;
	}

	getSelectedNode(): SessionTreeNode | undefined {
		return this.filteredNodes[this.selectedIndex]?.node;
	}

	updateNodeLabel(entryId: string, label: string | undefined, labelTimestamp?: string): void {
		for (const flatNode of this.flatNodes) {
			if (flatNode.node.entry.id === entryId) {
				flatNode.node.label = label;
				flatNode.node.labelTimestamp = label ? (labelTimestamp ?? new Date().toISOString()) : undefined;
				break;
			}
		}
	}

	private getStatusLabels(): string {
		let labels = "";
		switch (this.filterMode) {
			case "no-tools":
				labels += " [no-tools]";
				break;
			case "user-only":
				labels += " [user]";
				break;
			case "labeled-only":
				labels += " [labeled]";
				break;
			case "all":
				labels += " [all]";
				break;
		}
		if (this.showLabelTimestamps) {
			labels += " [+label time]";
		}
		return labels;
	}

	render(width: number): string[] {
		const lines: string[] = [];

		if (this.filteredNodes.length === 0) {
			lines.push(truncateToWidth(theme.fg("muted", "  No entries found"), width));
			lines.push(truncateToWidth(theme.fg("muted", `  (0/0)${this.getStatusLabels()}`), width));
			return lines;
		}

		const startIndex = Math.max(
			0,
			Math.min(
				this.selectedIndex - Math.floor(this.maxVisibleLines / 2),
				this.filteredNodes.length - this.maxVisibleLines,
			),
		);
		const endIndex = Math.min(startIndex + this.maxVisibleLines, this.filteredNodes.length);

		for (let i = startIndex; i < endIndex; i++) {
			const flatNode = this.filteredNodes[i];
			const entry = flatNode.node.entry;
			const isSelected = i === this.selectedIndex;

			const cursor = isSelected ? theme.fg("accent", "› ") : "  ";

			const isFolded = this.foldedNodes.has(entry.id);
			const foldMarker = isFolded ? theme.fg("accent", "⊞ ") : "";

			const isOnActivePath = this.activePathIds.has(entry.id);
			const pathMarker = isOnActivePath ? theme.fg("accent", "• ") : "";

			const label = flatNode.node.label ? theme.fg("warning", `[${flatNode.node.label}] `) : "";
			const labelTimestamp =
				this.showLabelTimestamps && flatNode.node.label && flatNode.node.labelTimestamp
					? theme.fg("muted", `${formatLabelTimestamp(flatNode.node.labelTimestamp)} `)
					: "";
			const content = getEntryDisplayText(flatNode.node, isSelected, this.toolCallMap);

			let line = cursor + foldMarker + pathMarker + label + labelTimestamp + content;
			if (isSelected) {
				line = theme.bg("selectedBg", line);
			}
			lines.push(truncateToWidth(line, width));
		}

		lines.push(
			truncateToWidth(
				theme.fg("muted", `  (${this.selectedIndex + 1}/${this.filteredNodes.length})${this.getStatusLabels()}`),
				width,
			),
		);

		return lines;
	}

	handleInput(keyData: string): void {
		const state = {
			selectedIndex: this.selectedIndex,
			filteredNodes: this.filteredNodes,
			searchQuery: this.searchQuery,
			filterMode: this.filterMode,
			foldedNodes: this.foldedNodes,
			showLabelTimestamps: this.showLabelTimestamps,
			maxVisibleLines: this.maxVisibleLines,
			visibleParentMap: this.visibleParentMap,
			visibleChildrenMap: this.visibleChildrenMap,
			onSelect: this.onSelect,
			onCancel: this.onCancel,
			onLabelEdit: this.onLabelEdit,
			applyFilter: () => this.applyFilter(),
		};
		handleTreeListInput(keyData, state);
		this.selectedIndex = state.selectedIndex;
		this.searchQuery = state.searchQuery;
		this.filterMode = state.filterMode;
		this.showLabelTimestamps = state.showLabelTimestamps;
	}
}
