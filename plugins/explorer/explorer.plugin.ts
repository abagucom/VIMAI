import { Config } from '../../src/core/config.js';
import { Rect } from '../../src/core/layout.js';
import {
	BuiltinPluginContext,
	formatLogPath,
	pluginLog,
	SidebarCommand,
	SidebarCommandType,
	SidebarPlugin,
	WorkspaceShortcutPickerPlugin,
} from '../../src/core/plugins.js';

import * as constants from './explorer.constants.js';

import { ExplorerGitAction, ExplorerGitActionId, ExplorerGitActionRunner } from './explorer.git-actions.js';

import {
	GitHandlerState,
	refreshGitActionState,
	renderGitActionLabel,
} from './explorer-git-handler.js';

import { ItemOpsState } from './explorer-item-ops.js';
import { dispatchExplorerKey } from './explorer-key-dispatcher.js';

import { PickerKeyHandlerState } from './explorer-picker-keys.js';
import { buildPrefixLines } from './explorer-rendering-helper.js';

import {
	buildContentRows,
} from './explorer-row-renderer.js';

import {
	currentGitActions,
	currentSelectableCount,
	currentSelectableEntries,
	selectedGitAction,
	selectedItem,
	selectedStagedFilePath,
} from './explorer-selectable.js';

import { moveSelectionWithoutPreview, SelectionState } from './explorer-selection.js';
import { ExplorerService } from './explorer.service.js';

import {
	getGitState,
	getItemOpsState,
	getPickerKeyState,
	getSelectionState,
	getWorkspaceActionsState,
	getWorkspaceState,
} from './explorer-state-helpers.js';

import {
	ExplorerContentRow,
	ExplorerEntry,
	ExplorerExternalEntry,
	ExplorerState,
	ExplorerWorkspaceSnapshot,
	ExternalPickerMode,
	WorkspaceMode,
} from './explorer.types.js';

import {
	beginExternalFilePicker,
	beginExternalFolderPicker,
	beginWorkspaceShortcutOpen,
	beginWorkspaceShortcutSave,
	commitWorkspaceSave,
	completeWorkspaceShortcutSave,
	exitExternalPickerMode,
	exitWorkspaceMode,
	failWorkspaceShortcutSave,
	handleExternalFilePrimaryAction,
	handleExternalFileSecondaryAction,
	handleWorkspaceOpenPrimaryAction,
	handleWorkspaceOpenSecondaryAction,
	navigateLeftLocally,
	rebaseIntoSelectedDirectoryLocally,
	startExternalFilePickerMode,
	startExternalFolderPickerMode,
	startWorkspaceOpenMode,
	startWorkspaceSaveMode,
	toggleSelectedDirectoryLocally,
	WorkspaceActionsState,
} from './explorer-workspace-actions.js';

import { WorkspaceHandlerState } from './explorer-workspace-handler.js';

export const pluginId = constants.EXPLORER_SIDEBAR_PLUGIN_ID;
export const pluginOrder = 10;

export class ExplorerPlugin implements SidebarPlugin, WorkspaceShortcutPickerPlugin {
	readonly id = constants.EXPLORER_SIDEBAR_PLUGIN_ID;
	label = 'explorer';
	title = 'Explorer';

	items: ExplorerEntry[] = [];
	selected = 0;
	expanded = new Set<string>();
	roots: string[] = ['/'];
	workspaceItemCount = 0;
	externalEntries: ExplorerExternalEntry[] = [];

	context: BuiltinPluginContext | null = null;
	service: ExplorerService = new ExplorerService();

	createMode: 'file' | 'dir' | null = null;
	createName = '';

	openPending = false;
	prefixPending = false;
	deletePending = false;
	restorePending = false;

	deletedPaths: { path: string; isDir: boolean; rootIndex: number }[] = [];

	workspaceMode: WorkspaceMode | null = null;
	workspaceSaveName = '';
	workspaceSnapshot: ExplorerWorkspaceSnapshot | null = null;
	workspaceNotice: string | null = null;

	externalPickerMode: ExternalPickerMode | null = null;

	gitActionRunner: ExplorerGitActionRunner = new ExplorerGitActionRunner();
	stagedFiles: string[] = [];
	stagedFilesExpanded = true;
	selectedStagedFiles = new Set<string>();
	gitActionMessages: Record<string, string> = {};

	private refreshScheduled = false;
	private refreshPending = false;
	private refreshRequestedRoots: string[] | null = null;

	suppressNextSelectEvent = false;

	private lastRenderedContentRows: ExplorerContentRow[] = [];
	private lastRenderedInnerWidth = 1;
	renderedPrefixLineCount = 0;

	onRootsChanged?: (roots: string[]) => void = (roots) => {
		this.roots = roots;
	};

	commandLabel(): string {
		return 'explorer';
	}

	handleClick(_area: Rect, _col: number, _row: number): SidebarCommand[] {
		return [];
	}

	constructor(rootOrService?: string | ExplorerService) {
		if (typeof rootOrService === 'string') {
			this.roots = [rootOrService];
		} else if (rootOrService) {
			this.service = rootOrService;
		}
	}

	async init(context: BuiltinPluginContext): Promise<void> {
		this.context = context;
		this.roots = [context.workspaceRoot];
		await this.refreshItems();
	}

	async refresh(): Promise<void> {
		await this.refreshItems();
	}

	persistState(): ExplorerState {
		return {
			expanded: Array.from(this.expanded),
			roots: this.roots,
			selected: this.selected,
			externalEntries: this.externalEntries,
		};
	}

	restoreState(cwd: string, state: any): void {
		this.workspaceMode = null;
		this.workspaceSnapshot = null;
		this.workspaceSaveName = '';
		this.workspaceNotice = '';
		this.renderedPrefixLineCount = 0;
		this.createMode = null;
		this.createName = '';
		this.openPending = false;
		this.prefixPending = false;
		this.deletePending = false;
		this.restorePending = false;
		this.externalPickerMode = null;
		this.suppressNextSelectEvent = false;
		if (state) {
			this.expanded = new Set(state.expanded || []);
			this.roots = state.roots || [cwd];
			this.selected = state.selected || 0;
			this.externalEntries = Array.isArray(state.externalEntries)
				? state.externalEntries.filter((entry: ExplorerExternalEntry | null | undefined): entry is ExplorerExternalEntry => Boolean(entry?.path && typeof entry.isDir === 'boolean'))
				: [];
		} else {
			this.roots = [cwd];
			this.externalEntries = [];
		}
	}

	async setWorkspacePaths(paths: string[]): Promise<void> {
		this.roots = paths.length > 0 ? paths : ['/'];
		await this.refreshItems();
	}

	log(msg: string): void {
		pluginLog(constants.EXPLORER_SIDEBAR_PLUGIN_ID, msg);
	}

	currentWorkspaceRoot(): string {
		return this.roots[0] ?? '/';
	}

	describePath(p: string): string {
		return formatLogPath(p, this.roots[0] ?? '/');
	}

	async scheduleRefresh(explicitRoots?: string[]): Promise<void> {
		if (explicitRoots) this.refreshRequestedRoots = explicitRoots;
		if (this.refreshScheduled) {
			this.refreshPending = true;
			return;
		}
		this.refreshScheduled = true;
		Promise.resolve().then(async () => {
			this.refreshScheduled = false;
			const targetRoots = this.refreshRequestedRoots ?? undefined;
			this.refreshRequestedRoots = null;
			await this.refreshItems(targetRoots);
			if (this.refreshPending) {
				this.refreshPending = false;
				await this.scheduleRefresh();
			}
		});
	}

	private async refreshItems(explicitRoots?: string[]): Promise<void> {
		const targetRoots = explicitRoots ?? this.roots;
		const scannedItems = await this.service.scanRoots(targetRoots, this.expanded);
		this.items = scannedItems;
		this.workspaceItemCount = scannedItems.length;
		this.selected = Math.min(this.selected, Math.max(0, this.currentSelectableCount() - 1));
		await this.refreshGitActionState();
	}

	getGitState(): GitHandlerState { return getGitState(this); }
	getWorkspaceState(): WorkspaceHandlerState { return getWorkspaceState(this); }
	getWorkspaceActionsState(): WorkspaceActionsState { return getWorkspaceActionsState(this); }
	getItemOpsState(): ItemOpsState { return getItemOpsState(this); }
	getSelectionState(): SelectionState { return getSelectionState(this); }
	getPickerKeyState(): PickerKeyHandlerState { return getPickerKeyState(this); }

	private async refreshGitActionState(): Promise<void> {
		await refreshGitActionState(this.getGitState());
	}

	async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
		return dispatchExplorerKey(this, ch, key, config);
	}

	moveSelectionWithoutPreview(delta: number): void {
		moveSelectionWithoutPreview(this.getSelectionState(), delta);
	}

	buildOpenFileCommand(filePath: string, focus: boolean, addToOpenEditors: boolean): SidebarCommand[] {
		return [
			{
				type: SidebarCommandType.OpenFile,
				payload: { path: filePath, focus, addToOpenEditors },
			},
		];
	}

	selectGitAction(actionId: ExplorerGitActionId): void {
		const selectableIndex = this.currentSelectableEntries().findIndex((entry) => entry.kind === 'action' && entry.actionId === actionId);
		if (selectableIndex >= 0) this.selected = selectableIndex;
	}

	currentSelectableCount(): number { return currentSelectableCount(this); }
	currentGitActions(): readonly ExplorerGitAction[] { return currentGitActions(this); }
	currentSelectableEntries() { return currentSelectableEntries(this); }
	selectedItem(): ExplorerEntry | null { return selectedItem(this); }
	selectedGitAction(): ExplorerGitAction | null { return selectedGitAction(this); }
	selectedStagedFilePath(): string | null { return selectedStagedFilePath(this); }

	hasGitActionSection(): boolean { return this.currentGitActions().length > 0; }
	shouldRenderExternalEntries(): boolean { return !this.workspaceMode && !this.externalPickerMode; }

	async beginWorkspaceShortcutSave(browserRoot: string, defaultFileName: string): Promise<void> { return beginWorkspaceShortcutSave(this.getWorkspaceActionsState(), browserRoot, defaultFileName); }
	async beginWorkspaceShortcutOpen(browserRoot: string): Promise<void> { return beginWorkspaceShortcutOpen(this.getWorkspaceActionsState(), browserRoot); }
	async beginExternalFilePicker(browserRoot: string): Promise<void> { return beginExternalFilePicker(this.getWorkspaceActionsState(), browserRoot); }
	async beginExternalFolderPicker(browserRoot: string): Promise<void> { return beginExternalFolderPicker(this.getWorkspaceActionsState(), browserRoot); }
	async completeWorkspaceShortcutSave(savedPath: string): Promise<void> { return completeWorkspaceShortcutSave(this.getWorkspaceActionsState(), savedPath); }
	async failWorkspaceShortcutSave(message: string): Promise<void> { return failWorkspaceShortcutSave(this.getWorkspaceActionsState(), message); }

	async startWorkspaceSaveMode(): Promise<SidebarCommand[]> { return startWorkspaceSaveMode(this.getWorkspaceActionsState()); }
	async startWorkspaceOpenMode(): Promise<SidebarCommand[]> { return startWorkspaceOpenMode(this.getWorkspaceActionsState()); }
	async exitWorkspaceMode(cancelled: boolean): Promise<void> { return exitWorkspaceMode(this.getWorkspaceActionsState(), cancelled); }
	async startExternalFilePickerMode(): Promise<SidebarCommand[]> { return startExternalFilePickerMode(this.getWorkspaceActionsState()); }
	async startExternalFolderPickerMode(): Promise<SidebarCommand[]> { return startExternalFolderPickerMode(this.getWorkspaceActionsState()); }
	async exitExternalPickerMode(cancelled: boolean): Promise<void> { return exitExternalPickerMode(this.getWorkspaceActionsState(), cancelled); }
	commitWorkspaceSave(): Promise<SidebarCommand[]> { return commitWorkspaceSave(this.getWorkspaceActionsState()); }
	handleWorkspaceOpenPrimaryAction(): Promise<SidebarCommand[]> { return handleWorkspaceOpenPrimaryAction(this.getWorkspaceActionsState()); }
	handleWorkspaceOpenSecondaryAction(): Promise<SidebarCommand[]> { return handleWorkspaceOpenSecondaryAction(this.getWorkspaceActionsState()); }
	handleExternalFilePrimaryAction(): Promise<SidebarCommand[]> { return handleExternalFilePrimaryAction(this.getWorkspaceActionsState()); }
	handleExternalFileSecondaryAction(): Promise<SidebarCommand[]> { return handleExternalFileSecondaryAction(this.getWorkspaceActionsState()); }
	toggleSelectedDirectoryLocally(): Promise<void> { return toggleSelectedDirectoryLocally(this.getWorkspaceActionsState()); }
	rebaseIntoSelectedDirectoryLocally(): Promise<void> { return rebaseIntoSelectedDirectoryLocally(this.getWorkspaceActionsState()); }
	navigateLeftLocally(): Promise<void> { return navigateLeftLocally(this.getWorkspaceActionsState()); }

	renderLines(innerWidth: number): string[] {
		const prefixLines = buildPrefixLines(this, innerWidth);
		this.renderedPrefixLineCount = prefixLines.length;
		this.lastRenderedInnerWidth = innerWidth;
		this.lastRenderedContentRows = buildContentRows(
			this.items,
			this.workspaceItemCount,
			this.selectedItem(),
			this.selected,
			this.expanded,
			() => this.shouldRenderExternalEntries(),
			() => this.hasGitActionSection(),
			this.currentGitActions(),
			this.stagedFilesExpanded,
			this.stagedFiles,
			this.selectedStagedFiles,
			this.gitActionMessages,
			(action: ExplorerGitAction) => renderGitActionLabel(action),
			innerWidth,
		);
		return [...prefixLines, ...this.lastRenderedContentRows.map((row) => row.line)];
	}

	selectedIndex(): number | null {
		if (this.selected < 0 || this.selected >= this.currentSelectableCount()) return null;
		const rowIndex = this.currentContentRows().findIndex((row) => row.selectableIndex === this.selected);
		return rowIndex < 0 ? null : this.nonItemPrefixLineCount() + rowIndex;
	}

	currentContentRows(): ExplorerContentRow[] {
		return this.lastRenderedContentRows.length > 0
			? this.lastRenderedContentRows
			: buildContentRows(
				this.items,
				this.workspaceItemCount,
				this.selectedItem(),
				this.selected,
				this.expanded,
				() => this.shouldRenderExternalEntries(),
				() => this.hasGitActionSection(),
				this.currentGitActions(),
				this.stagedFilesExpanded,
				this.stagedFiles,
				this.selectedStagedFiles,
				this.gitActionMessages,
				(action: ExplorerGitAction) => renderGitActionLabel(action),
				this.lastRenderedInnerWidth,
			);
	}

	nonItemPrefixLineCount(): number {
		if (this.renderedPrefixLineCount > 0) return this.renderedPrefixLineCount;
		const workspaceNoticeLineCount = this.workspaceNotice ? 1 : 0;
		if (this.workspaceMode === 'save' || this.externalPickerMode) return workspaceNoticeLineCount + 3;
		if (this.workspaceMode === 'open' || this.createMode || this.openPending || this.prefixPending || this.deletePending || this.restorePending) {
			return workspaceNoticeLineCount + 1;
		}
		return workspaceNoticeLineCount + 2;
	}

	async handleSelect(index: number): Promise<SidebarCommand[]> {
		if (this.shouldIgnoreSelectEvent(index)) {
			this.suppressNextSelectEvent = false;
			return [];
		}

		const rowIndex = index - this.nonItemPrefixLineCount();
		const row = rowIndex >= 0 ? this.currentContentRows()[rowIndex] : null;
		const itemIndex = row?.selectableIndex ?? -1;

		if (itemIndex < 0 || itemIndex >= this.currentSelectableCount()) {
			return [];
		}

		this.selected = itemIndex;

		if (this.workspaceMode || this.externalPickerMode) {
			return [];
		}

		return this.previewSelectedItem();
	}

	private shouldIgnoreSelectEvent(index: number): boolean {
		if (!this.suppressNextSelectEvent) return false;
		const expectedIndex = this.selectedIndex();
		if (expectedIndex === null) return true;
		return index === expectedIndex;
	}

	private previewSelectedItem(): SidebarCommand[] {
		if (this.selectedGitAction() || this.selectedStagedFilePath()) return [];
		const item = this.selectedItem();
		if (item && !item.isDir) {
			return this.buildOpenFileCommand(item.path, constants.PREVIEW_FILE_FOCUS, constants.PREVIEW_FILE_ADD_TO_OPEN_EDITORS);
		}
		return [];
	}

	render(bounds: Rect): string[] {
		return this.renderLines(Math.max(1, bounds.width - 2));
	}
}
