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
}

export const SIDEBAR_BORDER_OFFSET = 1;

export function readSidebarNavState(sidebarNav: blessed.Widgets.ListElement): {
	selected: number;
	itemCount: number;
	pageSize: number;
} {
	const nav = sidebarNav as SidebarNavElement;
	const selected = typeof nav.selected === "number" ? nav.selected : 0;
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
	if (itemCount === 0) return;
	const nextIndex = CircularNavigation.move(selected, delta, itemCount);
	sidebarNav.select(nextIndex);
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
