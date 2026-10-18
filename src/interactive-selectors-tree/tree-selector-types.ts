export interface SessionTreeNode {
	id: string;
	parentId: string | null;
	children: SessionTreeNode[];
	entry?: any;
	label?: string;
	[key: string]: any;
}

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
