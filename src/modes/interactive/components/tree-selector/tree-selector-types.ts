import type { SessionTreeNode } from "../../../../core/session-manager/session-manager.js";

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
}

export type FilterMode = "default" | "no-tools" | "user-only" | "labeled-only" | "all";

export interface ToolCallInfo {
	name: string;
	args: Record<string, unknown>;
}
