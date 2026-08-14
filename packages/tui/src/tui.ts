import type { Terminal } from "./terminal.js";
import { Container } from "./tui-container.js";
import { deleteKittyImages } from "./tui-kitty.js";
import { type OverlayEntry } from "./tui-overlay.js";
import { executeRender } from "./tui-render-engine.js";
import {
	isFocusable,
	type Component,
	type InputListener,
	type OverlayHandle,
	type OverlayOptions,
} from "./tui-types.js";

export * from "./tui-types.js";
export * from "./tui-container.js";
export * from "./tui-kitty.js";
export * from "./tui-overlay.js";
export * from "./tui-render-utils.js";
export * from "./tui-render-engine.js";

export class TUI extends Container {
	terminal: Terminal;
	previousLines: string[] = [];
	previousKittyImageIds = new Set<number>();
	previousWidth = 0;
	previousHeight = 0;
	previousViewportTop = 0;
	private inputListeners = new Set<InputListener>();

	public onDebug?: () => void;

	private renderScheduled = false;
	private renderRequested = false;
	stopped = false;
	cursorRow = 0;
	hardwareCursorRow = 0;
	showHardwareCursor = true;
	clearOnShrink = process.env.PI_CLEAR_ON_SHRINK === "1";
	maxLinesRendered = 0;
	fullRedrawCount = 0;
	private focusedComponent: Component | null = null;
	overlayStack: OverlayEntry[] = [];

	constructor(terminal: Terminal, showHardwareCursor?: boolean) {
		super();
		this.terminal = terminal;
		if (showHardwareCursor !== undefined) this.showHardwareCursor = showHardwareCursor;
	}

	get fullRedraws(): number { return this.fullRedrawCount; }
	getShowHardwareCursor(): boolean { return this.showHardwareCursor; }

	setShowHardwareCursor(enabled: boolean): void {
		this.showHardwareCursor = enabled;
		if (!enabled) this.terminal.hideCursor();
		else this.terminal.showCursor();
	}

	getClearOnShrink(): boolean { return this.clearOnShrink; }
	setClearOnShrink(enabled: boolean): void { this.clearOnShrink = enabled; }

	setFocus(component: Component | null): void {
		if (this.focusedComponent === component) return;
		if (isFocusable(this.focusedComponent)) this.focusedComponent.focused = false;
		this.focusedComponent = component;
		if (isFocusable(component)) component.focused = true;
		this.requestRender();
	}

	showOverlay(component: Component, options?: OverlayOptions): OverlayHandle {
		const handleComponent = component;
		const entry: OverlayEntry = { component, options, focusOrder: options?.focusOrder ?? 0 };
		this.overlayStack.push(entry);

		const topmost = this.getTopmostVisibleOverlay();
		if (topmost) this.setFocus(topmost.component);
		else this.requestRender();

		return {
			hide: () => {
				const idx = this.overlayStack.findIndex((e) => e.component === handleComponent);
				if (idx !== -1) {
					this.overlayStack.splice(idx, 1);
					const newTopmost = this.getTopmostVisibleOverlay();
					if (newTopmost) this.setFocus(newTopmost.component);
					else this.setFocus(null);
				}
			},
			isFocused: () => this.focusedComponent === handleComponent,
		};
	}

	hideOverlay(): void {
		if (this.overlayStack.length > 0) {
			this.overlayStack.pop();
			const topmost = this.getTopmostVisibleOverlay();
			if (topmost) this.setFocus(topmost.component);
			else this.setFocus(null);
		}
	}

	hasOverlay(): boolean { return this.overlayStack.some((e) => this.isOverlayVisible(e)); }

	isOverlayVisible(entry: OverlayEntry): boolean {
		if (!entry.options?.visible) return true;
		return entry.options.visible();
	}

	private getTopmostVisibleOverlay(): OverlayEntry | undefined {
		const visible = this.overlayStack.filter((e) => this.isOverlayVisible(e));
		if (visible.length === 0) return undefined;
		visible.sort((a, b) => a.focusOrder - b.focusOrder);
		return visible[visible.length - 1];
	}

	override invalidate(): void {
		super.invalidate();
		this.requestRender();
	}

	start(): void {
		this.stopped = false;
		if (!this.showHardwareCursor) this.terminal.hideCursor();
		else this.terminal.showCursor();

		this.terminal.onData((data) => this.handleInput(data));
		this.terminal.onResize(() => this.requestRender(true));
		this.requestRender();
	}

	addInputListener(listener: InputListener): () => void {
		this.inputListeners.add(listener);
		return () => { this.inputListeners.delete(listener); };
	}

	removeInputListener(listener: InputListener): void { this.inputListeners.delete(listener); }

	stop(): void {
		this.stopped = true;
		this.terminal.showCursor();
		if (this.previousKittyImageIds.size > 0) {
			this.terminal.write(deleteKittyImages(this.previousKittyImageIds));
		}
	}

	requestRender(force = false): void {
		if (this.stopped) return;

		if (force) {
			this.previousLines = [];
			this.previousKittyImageIds.clear();
			this.previousWidth = 0;
			this.previousHeight = 0;
			this.previousViewportTop = 0;
			this.cursorRow = 0;
			this.hardwareCursorRow = 0;
			this.maxLinesRendered = 0;
		}

		this.renderRequested = true;
		if (!this.renderScheduled) {
			this.renderScheduled = true;
			queueMicrotask(() => this.scheduleRender());
		}
	}

	private scheduleRender(): void {
		this.renderScheduled = false;
		if (this.renderRequested) {
			this.renderRequested = false;
			this.doRender();
		}
	}

	private handleInput(data: string): void {
		if (data === "\x04" && this.onDebug) {
			this.onDebug();
			return;
		}

		const match = data.match(/^\x1b\[6;(\d+);(\d+)t$/);
		if (match) return;

		for (const listener of this.inputListeners) {
			const result = listener(data);
			if (result?.consume) return;
			if (result?.data !== undefined) data = result.data;
		}

		const topmostOverlay = this.getTopmostVisibleOverlay();
		if (topmostOverlay) {
			topmostOverlay.component.handleInput(data);
			return;
		}

		if (this.focusedComponent) {
			this.focusedComponent.handleInput(data);
		} else {
			super.handleInput(data);
		}
	}

	private doRender(): void {
		executeRender({
			terminal: this.terminal,
			previousLines: this.previousLines,
			previousKittyImageIds: this.previousKittyImageIds,
			previousWidth: this.previousWidth,
			previousHeight: this.previousHeight,
			previousViewportTop: this.previousViewportTop,
			cursorRow: this.cursorRow,
			hardwareCursorRow: this.hardwareCursorRow,
			showHardwareCursor: this.showHardwareCursor,
			clearOnShrink: this.clearOnShrink,
			maxLinesRendered: this.maxLinesRendered,
			fullRedrawCount: this.fullRedrawCount,
			overlayStack: this.overlayStack,
			stopped: this.stopped,
			render: (width: number) => this.render(width),
			isOverlayVisible: (entry) => this.isOverlayVisible(entry),
			positionHardwareCursor: (cursorPos, totalLines) => this.positionHardwareCursor(cursorPos, totalLines),
			stop: () => this.stop(),
		});
	}

	positionHardwareCursor(cursorPos: { row: number; col: number } | null, totalLines: number): void {
		if (!cursorPos || totalLines <= 0) {
			this.terminal.hideCursor();
			return;
		}

		const targetRow = Math.max(0, Math.min(cursorPos.row, totalLines - 1));
		const targetCol = Math.max(0, cursorPos.col);

		const rowDelta = targetRow - this.hardwareCursorRow;
		let buffer = "";
		if (rowDelta > 0) buffer += `\x1b[${rowDelta}B`;
		else if (rowDelta < 0) buffer += `\x1b[${-rowDelta}A`;
		buffer += `\x1b[${targetCol + 1}G`;

		if (buffer) this.terminal.write(buffer);

		this.hardwareCursorRow = targetRow;
		if (this.showHardwareCursor) this.terminal.showCursor();
		else this.terminal.hideCursor();
	}
}
