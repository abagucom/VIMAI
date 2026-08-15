import type { Terminal } from "./terminal.js";
import { Container } from "./tui-container.js";
import { deleteKittyImages } from "./tui-kitty.js";
import { type OverlayEntry } from "./tui-overlay.js";
import { executeRender } from "./tui-render-engine.js";
import {
	isFocusable,
	setCellDimensions,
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

	private nextFocusOrder = 1;
	private lastBaseFocus: Component | null = null;

	setFocus(component: Component | null): void {
		if (this.focusedComponent === component) return;
		if (isFocusable(this.focusedComponent)) this.focusedComponent.focused = false;
		this.focusedComponent = component;
		if (isFocusable(component)) component.focused = true;
		if (component && !this.overlayStack.some((e) => e.component === component)) {
			this.lastBaseFocus = component;
		}
		this.requestRender();
	}

	private restoreFocus(preferredFallback?: Component | null, excludeComponent?: Component): void {
		const visibleCapturing = this.overlayStack.filter(
			(e) => e.component !== excludeComponent && this.isOverlayVisible(e) && !e.options?.nonCapturing,
		);
		if (visibleCapturing.length > 0) {
			visibleCapturing.sort((a, b) => a.focusOrder - b.focusOrder);
			this.setFocus(visibleCapturing[visibleCapturing.length - 1].component);
			return;
		}

		if (preferredFallback !== undefined && preferredFallback !== excludeComponent) {
			if (preferredFallback === null) {
				this.setFocus(null);
				return;
			}
			const entry = this.overlayStack.find((e) => e.component === preferredFallback);
			if (!entry || this.isOverlayVisible(entry)) {
				this.setFocus(preferredFallback);
				return;
			}
		}

		this.setFocus(this.lastBaseFocus ?? this.children[0] ?? null);
	}

	showOverlay(component: Component, options?: OverlayOptions): OverlayHandle {
		const handleComponent = component;
		let hidden = false;
		let currentOptions = options ? { ...options } : {};
		const focusOrder = currentOptions.focusOrder ?? this.nextFocusOrder++;

		const entry: OverlayEntry & { hidden?: boolean } = {
			component,
			options: currentOptions,
			focusOrder,
			get hidden() {
				return hidden;
			},
			set hidden(val: boolean) {
				hidden = val;
			},
		};
		this.overlayStack.push(entry);

		const preFocus = this.focusedComponent;

		if (!currentOptions.nonCapturing) {
			entry.focusOrder = this.nextFocusOrder++;
			this.setFocus(component);
		} else {
			this.requestRender();
		}

		const handle: OverlayHandle = {
			hide: () => {
				handle.setHidden(true);
			},
			show: () => {
				handle.setHidden(false);
			},
			setHidden: (val: boolean) => {
				hidden = val;
				if (val) {
					if (this.focusedComponent === handleComponent) {
						this.restoreFocus(preFocus, handleComponent);
					}
				} else {
					if (!currentOptions.nonCapturing) {
						entry.focusOrder = this.nextFocusOrder++;
						this.setFocus(handleComponent);
					}
				}
				this.requestRender();
			},
			focus: () => {
				if (hidden || !this.isOverlayVisible(entry)) return;
				entry.focusOrder = this.nextFocusOrder++;
				this.setFocus(handleComponent);
			},
			unfocus: () => {
				if (this.focusedComponent === handleComponent) {
					this.restoreFocus(preFocus, handleComponent);
				}
			},
			isFocused: () => this.focusedComponent === handleComponent,
			updateOptions: (newOpts: Partial<OverlayOptions>) => {
				currentOptions = { ...currentOptions, ...newOpts };
				entry.options = currentOptions;
				this.requestRender();
			},
		};

		return handle;
	}

	hideOverlay(): void {
		if (this.overlayStack.length > 0) {
			this.overlayStack.pop();
			this.restoreFocus();
		}
	}

	hasOverlay(): boolean {
		return this.overlayStack.some((e) => this.isOverlayVisible(e));
	}

	isOverlayVisible(entry: OverlayEntry): boolean {
		if ((entry as { hidden?: boolean }).hidden) return false;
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

		this.terminal.start(
			(data: string) => this.handleInput(data),
			() => this.requestRender(false),
		);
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

	private forceNextRedraw = false;

	requestRender(force = false): void {
		if (this.stopped) return;

		if (force) {
			this.forceNextRedraw = true;
			this.previousLines = [];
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

	override handleInput(data: string): void {
		if (data === "\x04" && this.onDebug) {
			this.onDebug();
			return;
		}

		const match = data.match(/^\x1b\[6;(\d+);(\d+)t$/);
		if (match) {
			const heightPx = parseInt(match[1]!, 10);
			const widthPx = parseInt(match[2]!, 10);
			if (!isNaN(heightPx) && !isNaN(widthPx)) {
				setCellDimensions({ heightPx, widthPx });
			}
			return;
		}

		for (const listener of this.inputListeners) {
			const result = listener(data);
			if (result?.consume) return;
			if (result?.data !== undefined) data = result.data;
		}

		let targetComponent: Component | null = this.focusedComponent;
		if (targetComponent) {
			const entry = this.overlayStack.find((e) => e.component === targetComponent);
			if (entry && !this.isOverlayVisible(entry)) {
				this.restoreFocus(undefined, targetComponent);
				targetComponent = this.focusedComponent;
			}
		}

		if (targetComponent) {
			targetComponent.handleInput?.(data);
			return;
		}

		super.handleInput(data);
	}

	private doRender(): void {
		const forceRedraw = this.forceNextRedraw;
		this.forceNextRedraw = false;
		const state = {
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
			forceRedraw,
			render: (width: number) => this.render(width),
			isOverlayVisible: (entry: OverlayEntry) => this.isOverlayVisible(entry),
			positionHardwareCursor: (cursorPos: { row: number; col: number } | null, totalLines: number) =>
				this.positionHardwareCursor(cursorPos, totalLines),
			stop: () => this.stop(),
		};

		executeRender(state);

		this.previousLines = state.previousLines;
		this.previousKittyImageIds = state.previousKittyImageIds;
		this.previousWidth = state.previousWidth;
		this.previousHeight = state.previousHeight;
		this.previousViewportTop = state.previousViewportTop;
		this.cursorRow = state.cursorRow;
		this.hardwareCursorRow = state.hardwareCursorRow;
		this.maxLinesRendered = state.maxLinesRendered;
		this.fullRedrawCount = state.fullRedrawCount;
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
