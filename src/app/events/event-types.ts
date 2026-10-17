import blessed from "blessed";
import { CircularNavigation } from "../../utils/navigation.js";

export type SidebarNavElement = blessed.Widgets.ListElement & {
	selected?: number;
	items?: blessed.Widgets.BlessedElement[];
	height?: number | string;
};

export type SidebarElement = blessed.Widgets.ListElement & {
	vimaiSyncingSelection?: boolean;
};

export interface EventManagerActions {
	onQuit: () => Promise<void>;
	onToggleHelp: () => void;
	onSaveWorkspace: () => Promise<void>;
	onSplitVertical: () => void;
	onSplitHorizontal: () => void;
	onNewTab: () => void;
	onFocusNext: () => void;
	onFocusPrevious: () => void;
	onClosePane: () => void;
	onResetLayout: () => Promise<void> | void;
	onResizeWidthIncrease: () => void;
	onResizeWidthDecrease: () => void;
	onResizeHeightIncrease: () => void;
	onResizeHeightDecrease: () => void;
	onOpenFile?: () => Promise<void> | void;
	onNewFile?: () => Promise<void> | void;
}

export const SIDEBAR_BORDER_OFFSET = 1;
export const SIDEBAR_NAV_HEADER_OFFSET = 2;

export function readSidebarNavState(sidebarNav: blessed.Widgets.ListElement): {
	selected: number;
	itemCount: number;
	pageSize: number;
} {
	const nav = sidebarNav as SidebarNavElement;
	const selected = typeof nav.selected === "number" ? nav.selected : SIDEBAR_NAV_HEADER_OFFSET;
	const itemCount = Array.isArray(nav.items) ? nav.items.length : 0;
	const rawHeight =
		typeof nav.height === "number"
			? nav.height
			: typeof nav.height === "string"
				? Number.parseInt(nav.height, 10)
				: 0;

	return {
		selected,
		itemCount,
		pageSize: Math.max(1, rawHeight > 0 ? rawHeight - 1 : 1),
	};
}

export function moveSidebarNavSelection(
	sidebarNav: blessed.Widgets.ListElement,
	screen: blessed.Widgets.Screen,
	delta: number,
): void {
	const { selected, itemCount } = readSidebarNavState(sidebarNav);
	const viewCount = Math.max(0, itemCount - SIDEBAR_NAV_HEADER_OFFSET);
	if (viewCount === 0) return;
	const currentViewIndex = Math.max(0, selected - SIDEBAR_NAV_HEADER_OFFSET);
	const nextViewIndex = CircularNavigation.move(currentViewIndex, delta, viewCount);
	sidebarNav.select(SIDEBAR_NAV_HEADER_OFFSET + nextViewIndex);
	screen.render();
}

export function isFocusedWithin(screen: blessed.Widgets.Screen, target: blessed.Widgets.BlessedElement): boolean {
	let current = screen.focused as blessed.Widgets.BlessedElement | null;
	while (current) {
		if (current === target) return true;
		current = (current.parent as blessed.Widgets.BlessedElement | undefined) ?? null;
	}
	return false;
}
