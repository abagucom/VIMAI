import { type Component, type Focusable, getKeybindings, Input, truncateToWidth, visibleWidth } from "@earendil-works/vimai-tui";
import { KeybindingsManager } from "../../packages/tui/src/keyboard-matchers/keybindings.js";
import type { SessionInfo } from "../session-storage-io/session-manager.js";
import { theme } from "../interactive-theme-color/theme.js";
import { keyText } from "../modes/interactive-ui/renderers/keybinding-hints.js";
import { filterAndSortSessions, hasSessionName, type NameFilter, type SortMode } from "../interactive-selectors-search/session-selector-search.js";
import { buildSessionTree, flattenSessionTree, type FlatSessionNode } from "../interactive-ui/selectors-more/session-selector-tree.js";
import { canonicalizePath, formatSessionDate, shortenPath } from "../interactive-selectors-search/session-selector-utils.js";

export class SessionList implements Component, Focusable {
	private allSessions: SessionInfo[] = [];
	private filteredSessions: FlatSessionNode[] = [];
	private selectedIndex = 0;
	private searchInput: Input;
	private showCwd = false;
	private sortMode: SortMode = "threaded";
	private nameFilter: NameFilter = "all";
	private keybindings: KeybindingsManager;
	private showPath = false;
	private confirmingDeletePath: string | null = null;
	private currentSessionCanonicalPath?: string;
	public onSelect?: (sessionPath: string) => void;
	public onCancel?: () => void;
	public onExit: () => void = () => {};
	public onToggleScope?: () => void;
	public onToggleSort?: () => void;
	public onToggleNameFilter?: () => void;
	public onTogglePath?: (showPath: boolean) => void;
	public onDeleteConfirmationChange?: (path: string | null) => void;
	public onDeleteSession?: (sessionPath: string) => Promise<void>;
	public onRenameSession?: (sessionPath: string) => void;
	public onError?: (message: string) => void;
	private maxVisible = 10;

	private _focused = false;
	get focused(): boolean { return this._focused; }
	set focused(value: boolean) {
		this._focused = value;
		this.searchInput.focused = value;
	}

	constructor(
		sessions: SessionInfo[],
		showCwd: boolean,
		sortMode: SortMode,
		nameFilter: NameFilter,
		keybindings: KeybindingsManager,
		currentSessionFilePath?: string,
	) {
		this.allSessions = sessions;
		this.searchInput = new Input();
		this.showCwd = showCwd;
		this.sortMode = sortMode;
		this.nameFilter = nameFilter;
		this.keybindings = keybindings;
		this.currentSessionCanonicalPath = canonicalizePath(currentSessionFilePath);
		this.filterSessions("");

		this.searchInput.onSubmit = () => {
			if (this.filteredSessions[this.selectedIndex]) {
				const selected = this.filteredSessions[this.selectedIndex];
				if (this.onSelect) this.onSelect(selected.session.path);
			}
		};
	}

	getSelectedSessionPath(): string | undefined {
		return this.filteredSessions[this.selectedIndex]?.session.path;
	}

	setSortMode(sortMode: SortMode): void {
		this.sortMode = sortMode;
		this.filterSessions(this.searchInput.getValue());
	}

	setNameFilter(nameFilter: NameFilter): void {
		this.nameFilter = nameFilter;
		this.filterSessions(this.searchInput.getValue());
	}

	setSessions(sessions: SessionInfo[], showCwd: boolean): void {
		this.allSessions = sessions;
		this.showCwd = showCwd;
		this.filterSessions(this.searchInput.getValue());
	}

	private filterSessions(query: string): void {
		const trimmed = query.trim();
		const nameFiltered = this.nameFilter === "all" ? this.allSessions : this.allSessions.filter((s) => hasSessionName(s));

		if (this.sortMode === "threaded" && !trimmed) {
			this.filteredSessions = flattenSessionTree(buildSessionTree(nameFiltered));
		} else {
			const filtered = filterAndSortSessions(nameFiltered, query, this.sortMode, "all");
			this.filteredSessions = filtered.map((session) => ({ session, depth: 0, isLast: true, ancestorContinues: [] }));
		}
		this.selectedIndex = Math.min(this.selectedIndex, Math.max(0, this.filteredSessions.length - 1));
	}

	private setConfirmingDeletePath(path: string | null): void {
		this.confirmingDeletePath = path;
		this.onDeleteConfirmationChange?.(path);
	}

	private startDeleteConfirmationForSelectedSession(): void {
		const selected = this.filteredSessions[this.selectedIndex];
		if (!selected) return;
		if (this.isCurrentSessionPath(selected.session.path)) {
			this.onError?.("Cannot delete the currently active session");
			return;
		}
		this.setConfirmingDeletePath(selected.session.path);
	}

	private isCurrentSessionPath(path: string): boolean {
		if (!this.currentSessionCanonicalPath) return false;
		return (canonicalizePath(path) ?? path) === this.currentSessionCanonicalPath;
	}

	invalidate(): void {}

	render(width: number): string[] {
		const lines: string[] = [];
		lines.push(...this.searchInput.render(width));
		lines.push("");

		if (this.filteredSessions.length === 0) {
			let emptyMessage: string;
			if (this.nameFilter === "named") {
				const toggleKey = keyText("app.session.toggleNamedFilter");
				emptyMessage = this.showCwd
					? `  No named sessions found. Press ${toggleKey} to show all.`
					: `  No named sessions in current folder. Press ${toggleKey} to show all, or Tab to view all.`;
			} else if (this.showCwd) {
				emptyMessage = "  No sessions found";
			} else {
				emptyMessage = "  No sessions in current folder. Press Tab to view all.";
			}
			lines.push(theme.fg("muted", truncateToWidth(emptyMessage, width, "…")));
			return lines;
		}

		const startIndex = Math.max(0, Math.min(this.selectedIndex - Math.floor(this.maxVisible / 2), this.filteredSessions.length - this.maxVisible));
		const endIndex = Math.min(startIndex + this.maxVisible, this.filteredSessions.length);

		for (let i = startIndex; i < endIndex; i++) {
			const node = this.filteredSessions[i]!;
			const session = node.session;
			const isSelected = i === this.selectedIndex;
			const isConfirmingDelete = session.path === this.confirmingDeletePath;
			const isCurrent = this.isCurrentSessionPath(session.path);
			const prefix = this.buildTreePrefix(node);

			const hasName = !!session.name;
			const displayText = session.name ?? session.firstMessage;
			const normalizedMessage = displayText.replace(/[\x00-\x1f\x7f]/g, " ").trim();

			const age = formatSessionDate(session.modified);
			const msgCount = String(session.messageCount);
			let rightPart = `${msgCount} ${age}`;
			if (this.showCwd && session.cwd) rightPart = `${shortenPath(session.cwd)} ${rightPart}`;
			if (this.showPath) rightPart = `${shortenPath(session.path)} ${rightPart}`;

			const cursor = isSelected ? theme.fg("accent", "› ") : "  ";
			const prefixWidth = visibleWidth(prefix);
			const rightWidth = visibleWidth(rightPart) + 2;
			const availableForMsg = width - 2 - prefixWidth - rightWidth;
			const truncatedMsg = truncateToWidth(normalizedMessage, Math.max(10, availableForMsg), "…");

			let messageColor: "error" | "warning" | "accent" | null = null;
			if (isConfirmingDelete) messageColor = "error";
			else if (isCurrent) messageColor = "accent";
			else if (hasName) messageColor = "warning";
			let styledMsg = messageColor ? theme.fg(messageColor, truncatedMsg) : truncatedMsg;
			if (isSelected) styledMsg = theme.bold(styledMsg);

			const leftPart = cursor + theme.fg("dim", prefix) + styledMsg;
			const leftWidth = visibleWidth(leftPart);
			const spacing = Math.max(1, width - leftWidth - visibleWidth(rightPart));
			const styledRight = theme.fg(isConfirmingDelete ? "error" : "dim", rightPart);

			let line = leftPart + " ".repeat(spacing) + styledRight;
			if (isSelected) line = theme.bg("selectedBg", line);
			lines.push(truncateToWidth(line, width));
		}

		if (startIndex > 0 || endIndex < this.filteredSessions.length) {
			lines.push(theme.fg("muted", truncateToWidth(`  (${this.selectedIndex + 1}/${this.filteredSessions.length})`, width, "")));
		}

		return lines;
	}

	private buildTreePrefix(node: FlatSessionNode): string {
		if (node.depth === 0) return "";
		const parts = node.ancestorContinues.map((c) => (c ? "│  " : "   "));
		return parts.join("") + (node.isLast ? "└─ " : "├─ ");
	}

	handleInput(keyData: string): void {
		const kb = getKeybindings();

		if (this.confirmingDeletePath !== null) {
			if (kb.matches(keyData, "tui.select.confirm")) {
				const pathToDelete = this.confirmingDeletePath;
				this.setConfirmingDeletePath(null);
				void this.onDeleteSession?.(pathToDelete);
				return;
			}
			if (kb.matches(keyData, "tui.select.cancel")) {
				this.setConfirmingDeletePath(null);
				return;
			}
			return;
		}

		if (kb.matches(keyData, "tui.input.tab")) { this.onToggleScope?.(); return; }
		if (kb.matches(keyData, "app.session.toggleSort")) { this.onToggleSort?.(); return; }
		if (this.keybindings.matches(keyData, "app.session.toggleNamedFilter")) { this.onToggleNameFilter?.(); return; }
		if (kb.matches(keyData, "app.session.togglePath")) {
			this.showPath = !this.showPath;
			this.onTogglePath?.(this.showPath);
			return;
		}
		if (kb.matches(keyData, "app.session.delete")) { this.startDeleteConfirmationForSelectedSession(); return; }
		if (kb.matches(keyData, "app.session.rename")) {
			const selected = this.filteredSessions[this.selectedIndex];
			if (selected) this.onRenameSession?.(selected.session.path);
			return;
		}
		if (kb.matches(keyData, "app.session.deleteNoninvasive")) {
			if (this.searchInput.getValue().length > 0) {
				this.searchInput.handleInput(keyData);
				this.filterSessions(this.searchInput.getValue());
				return;
			}
			this.startDeleteConfirmationForSelectedSession();
			return;
		}

		if (kb.matches(keyData, "tui.select.up")) this.selectedIndex = Math.max(0, this.selectedIndex - 1);
		else if (kb.matches(keyData, "tui.select.down")) this.selectedIndex = Math.min(this.filteredSessions.length - 1, this.selectedIndex + 1);
		else if (kb.matches(keyData, "tui.select.pageUp")) this.selectedIndex = Math.max(0, this.selectedIndex - this.maxVisible);
		else if (kb.matches(keyData, "tui.select.pageDown")) this.selectedIndex = Math.min(this.filteredSessions.length - 1, this.selectedIndex + this.maxVisible);
		else if (kb.matches(keyData, "tui.select.confirm")) {
			const selected = this.filteredSessions[this.selectedIndex];
			if (selected && this.onSelect) this.onSelect(selected.session.path);
		} else if (kb.matches(keyData, "tui.select.cancel")) this.onCancel?.();
		else {
			this.searchInput.handleInput(keyData);
			this.filterSessions(this.searchInput.getValue());
		}
	}
}
