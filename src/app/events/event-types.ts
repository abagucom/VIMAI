import blessed from "blessed";
import type { Config } from "../app-entry/config.js";
import { CircularNavigation } from "../../utils/index.js";
import { ShortcutSequenceTracker } from "./input-dispatch.js";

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
export const SIDEBAR_NAV_HEADER_OFFSET = 0;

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

const RAW_MODE_EIO_CODE = 'EIO';
const MOUSE_FALLBACK_MESSAGE = 'Blessed mouse support disabled after terminal raw-mode EIO; continuing without mouse input.';
const TERMINAL_INPUT_UNAVAILABLE_MESSAGE = 'Terminal raw-mode input is unavailable in this terminal. VIMAI requires raw-mode keyboard support for its Blessed TUI. Run it in a terminal that supports raw mode or use --agent.';

export class TerminalInputUnavailableError extends Error {
	override readonly cause?: unknown;

	constructor(cause?: unknown) {
		super(TERMINAL_INPUT_UNAVAILABLE_MESSAGE);
		this.name = 'TerminalInputUnavailableError';
		this.cause = cause;
		this.stack = `${this.name}: ${this.message}`;
	}
}

export let mouseSupportEnabled = true;
export let mouseSupportInitialized = false;

function defaultMouseSupportProbe(): void {
	if (!process.stdin.isTTY || typeof process.stdin.setRawMode !== 'function') {
		mouseSupportEnabled = false;
		return;
	}
	if (process.stdin.isRaw) {
		return;
	}
	process.stdin.setRawMode(true);
	process.stdin.setRawMode(false);
}

export let mouseSupportProbe = defaultMouseSupportProbe;

export function resetMouseSupport(): void {
	mouseSupportEnabled = true;
	mouseSupportInitialized = false;
	mouseSupportProbe = defaultMouseSupportProbe;
}

export function setMouseSupportProbe(probe: () => void): void {
	mouseSupportEnabled = true;
	mouseSupportInitialized = false;
	mouseSupportProbe = probe;
}

export function isRawModeEio(error: unknown): error is NodeJS.ErrnoException {
	return typeof error === 'object' && error !== null && 'code' in error && (error as NodeJS.ErrnoException).code === RAW_MODE_EIO_CODE;
}

export function createTerminalInputUnavailableError(error: unknown): TerminalInputUnavailableError {
	return new TerminalInputUnavailableError(error);
}

export function initializeMouseSupport(): void {
	if (mouseSupportInitialized) return;
	mouseSupportInitialized = true;
	try {
		mouseSupportProbe();
	} catch (error) {
		if (!isRawModeEio(error)) throw error;
		throw createTerminalInputUnavailableError(error);
	}
}

export function createWithMouseFallback<T>(
	options: { mouse: boolean; keys?: boolean },
	createWidget: (inputOptions: { mouse: boolean; keys: boolean }) => T,
): T {
	const initialMouse = options.mouse && mouseSupportEnabled;
	const keys = options.keys ?? false;
	try {
		return createWidget({ mouse: initialMouse, keys });
	} catch (error) {
		if (!initialMouse || !isRawModeEio(error)) throw error;
		if (keys) throw createTerminalInputUnavailableError(error);
		mouseSupportEnabled = false;
		console.error(MOUSE_FALLBACK_MESSAGE);
		return createWidget({ mouse: false, keys });
	}
}

let termJsPatched = false;
let blessedUnicodePatched = false;

export function patchBlessedUnicode(): void {
	if (blessedUnicodePatched) return;
	blessedUnicodePatched = true;
	try {
		const unicode = (blessed as any).unicode;
		if (unicode && typeof unicode.charWidth === 'function' && !unicode.__vimai_patched__) {
			unicode.__vimai_patched__ = true;
			const origCharWidth = unicode.charWidth;
			unicode.charWidth = function (str: string, i: number) {
				const point = unicode.codePointAt(str, i);
				if ((point >= 0x1F000 && point <= 0x1FAFF) || (point >= 0x2600 && point <= 0x27BF)) {
					return 2;
				}
				return origCharWidth.call(this, str, i);
			};
			if (unicode.chars?.all && unicode.chars?.wide) {
				const emojiSource = '[\\uD83C-\\uD83E][\\uDC00-\\uDFFF]|[\\u2600-\\u27BF]\\uFE0F?';
				const origAll = unicode.chars.all.source;
				const origWide = unicode.chars.wide.source;
				unicode.chars.all = new RegExp(`(${emojiSource}|${origAll})`, 'g');
				unicode.chars.wide = new RegExp(`(${emojiSource}|${origWide})`, 'g');
			}
		}
	} catch {}
}

patchBlessedUnicode();

export function patchTermJs(): void {
	if (termJsPatched) return;
	termJsPatched = true;
	try {
		// eslint-disable-next-line @typescript-eslint/no-require-imports
		const termJs = require('term.js');
		const proto = termJs?.Terminal?.prototype;
		if (proto && !proto.__vimai_patched__) {
			proto.__vimai_patched__ = true;
			proto.setScrollRegion = function (params: number[]) {
				if (this.prefix) return;
				const maxRow = Math.max(0, this.rows - 1);
				const top = Math.max(0, Math.min(maxRow, (params[0] || 1) - 1));
				const bottom = Math.max(top, Math.min(maxRow, (params[1] || this.rows) - 1));
				this.scrollTop = top;
				this.scrollBottom = bottom;
				this.x = 0;
				this.y = 0;
			};
			const origWrite = proto.write;
			proto.write = function (data: string) {
				try {
					return origWrite.call(this, data);
				} catch {
					while (this.lines && this.lines.length < this.rows) {
						this.lines.push(this.blankLine ? this.blankLine() : []);
					}
					if (this.y >= this.rows) this.y = Math.max(0, this.rows - 1);
				}
			};
		}
	} catch {}
}

export function calculateSidebarMousePosition(
	sidebar: blessed.Widgets.ListElement,
	mouse: blessed.Widgets.Events.IMouseEventArg,
): { col: number; row: number } | null {
	const bounds = (sidebar as SidebarElement).lpos;
	if (!bounds || typeof mouse?.x !== 'number' || typeof mouse?.y !== 'number') return null;
	return {
		col: mouse.x - bounds.xi - SIDEBAR_BORDER_OFFSET,
		row: mouse.y - bounds.yi - SIDEBAR_BORDER_OFFSET,
	};
}

export function createShortcutTrackers(config: Config) {
	const paletteItemBindings: Record<string, string[]> = {};
	for (let i = 1; i <= 9; i++) {
		paletteItemBindings[`paletteItem${i}`] = [`${config.shortcuts.base_shortcut}+${i}`];
	}

	const shortcutTracker = new ShortcutSequenceTracker({
		fileSearchPopup: config.shortcuts.file_search_popup,
		search: config.shortcuts.search,
		commandPalette: config.shortcuts.command_palette,
		explorer: config.shortcuts.explorer,
		aicoder: config.shortcuts.aicoder,
		openFile: config.shortcuts.open_file,
		newFile: config.shortcuts.new_file,
		help: config.shortcuts.help,
		splitVertical: config.shortcuts.split_vertical,
		splitHorizontal: config.shortcuts.split_horizontal,
		newTab: config.shortcuts.new_tab,
		focusNext: config.shortcuts.focus_next,
		focusPrevious: config.shortcuts.focus_previous,
		closePane: config.shortcuts.close_pane,
		resetLayout: config.shortcuts.reset_layout,
		resizeWidthIncrease: config.shortcuts.resize_width_increase,
		resizeWidthDecrease: config.shortcuts.resize_width_decrease,
		resizeHeightIncrease: config.shortcuts.resize_height_increase,
		resizeHeightDecrease: config.shortcuts.resize_height_decrease,
		quit: config.shortcuts.quit,
		saveWorkspace: config.shortcuts.save_workspace,
		...paletteItemBindings,
	});

	const sidebarNavTracker = new ShortcutSequenceTracker({
		navUp: config.shortcuts.nav_up,
		navDown: config.shortcuts.nav_down,
		navPageUp: config.shortcuts.nav_page_up,
		navPageDown: config.shortcuts.nav_page_down,
		navOpen: [
			...config.shortcuts.nav_open,
			...config.shortcuts.nav_open_alt,
			...config.shortcuts.nav_right,
		],
		navLeft: config.shortcuts.nav_left,
	});

	return { shortcutTracker, sidebarNavTracker };
}

