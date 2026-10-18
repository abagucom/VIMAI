import { Config } from '../../src/app/app-entry/config.js';
import { Rect } from '../../src/system-layout/layout.js';
import {
	BuiltinPluginContext,
	formatLogPath,
	pluginLog,
	SidebarCommand,
	SidebarCommandType,
	SidebarPlugin,
	WorkspaceShortcutPickerPlugin,
} from '../../src/plugins-tool-read/plugins.js';
import * as constants from './explorer.constants.js';

import { ExplorerGitAction, ExplorerGitActionId, ExplorerGitActionRunner } from '../plugin-explorer-git/explorer.git-actions.js';

import {
	GitHandlerState,
	refreshGitActionState,
} from '../plugin-explorer-git/explorer-git-handler.js';

import { refreshItems } from '../plugin-explorer-view/explorer-item-builder.js';
import { commitDelete, commitRestore } from '../plugin-explorer-actions/explorer-item-ops.js';
import { ItemOpsState } from '../plugin-explorer-actions/explorer-item-ops.js';
import { dispatchExplorerKey } from '../plugin-explorer-git-actions/explorer-key-dispatcher.js';
import { PickerKeyHandlerState } from '../plugin-explorer-actions/explorer-picker-keys.js';

import {
	currentContentRows,
	handleSelect,
	nonItemPrefixLineCount,
	previewSelectedItem,
	render,
	renderLines,
	selectedIndex,
} from '../plugin-explorer-view/explorer-plugin-renderer.js';

import {
	currentFileActions,
	currentGitActions,
	currentSelectableCount,
	currentSelectableEntries,
	selectedFileAction,
	selectedGitAction,
	selectedItem,
	selectedStagedFilePath,
} from '../plugin-explorer-view-builder/explorer-selectable.js';

import { moveSelectionWithoutPreview, SelectionState } from '../plugin-explorer-view/explorer-selection.js';
import { persistExplorerPluginState, restoreExplorerPluginState } from '../plugin-explorer-git-actions/explorer-state-restorer.js';
import { ExplorerService } from './explorer.service.js';

import {
	getGitState,
	getItemOpsState,
	getPickerKeyState,
	getSelectionState,
	getWorkspaceActionsState,
	getWorkspaceState,
} from '../plugin-explorer-view/explorer-state-helpers.js';

import {
	ExplorerContentRow,
	ExplorerEntry,
	ExplorerExternalEntry,
	ExplorerFileAction,
	ExplorerFileActionId,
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
} from '../plugin-explorer-actions/explorer-workspace-actions.js';

import { WorkspaceHandlerState } from '../plugin-explorer-git-actions/explorer-workspace-handler.js';

export const pluginId = constants.EXPLORER_SIDEBAR_PLUGIN_ID;
export const pluginOrder = 10;

export function createBuiltinPlugin(context: BuiltinPluginContext): ExplorerPlugin {
	const plugin = new ExplorerPlugin();
	plugin.context = context;
	return plugin;
}

export class ExplorerPlugin implements SidebarPlugin, WorkspaceShortcutPickerPlugin {
	readonly id = constants.EXPLORER_SIDEBAR_PLUGIN_ID;
	label = 'Nav';
	title = 'Nav';

	items: ExplorerEntry[] = [];
	lastSelectedItem: ExplorerEntry | null = null;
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

	deletedStack: { originalPath: string; trashPath: string; isDir: boolean }[] = [];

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
	private refreshPromise: Promise<void> | null = null;

	suppressNextSelectEvent = false;
	directoryTransitionInFlight = false;

	lastRenderedContentRows: ExplorerContentRow[] = [];
	lastRenderedInnerWidth = 1;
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

	persistState(): ExplorerState { return persistExplorerPluginState(this); }
	restoreState(cwd: string, state: any): void { restoreExplorerPluginState(this, cwd, state); }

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
		return formatLogPath(this.roots[0] ?? '/', p);
	}

	async scheduleRefresh(explicitRoots?: string[]): Promise<void> {
		this.refreshPromise = this.refreshItems(explicitRoots);
		return this.refreshPromise;
	}

	private async refreshItems(explicitRoots?: string[]): Promise<void> {
		return refreshItems(this as any, explicitRoots);
	}

	getGitState(): GitHandlerState { return getGitState(this); }
	getWorkspaceState(): WorkspaceHandlerState { return getWorkspaceState(this); }
	getWorkspaceActionsState(): WorkspaceActionsState { return getWorkspaceActionsState(this); }
	getItemOpsState(): ItemOpsState { return getItemOpsState(this); }
	getSelectionState(): SelectionState { return getSelectionState(this); }
	getPickerKeyState(): PickerKeyHandlerState { return getPickerKeyState(this); }

	async refreshGitActionState(): Promise<void> {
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
				payload: { path: filePath, focus, add_to_open_editors: addToOpenEditors } as any,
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
	selectedItem(): ExplorerEntry | null {
		const item = selectedItem(this);
		if (item) {
			this.lastSelectedItem = item;
		}
		return item;
	}
	selectedGitAction(): ExplorerGitAction | null { return selectedGitAction(this); }
	selectedStagedFilePath(): string | null { return selectedStagedFilePath(this); }
	selectedFileAction(): ExplorerFileAction | null { return selectedFileAction(this); }
	currentFileActions(): readonly ExplorerFileAction[] { return currentFileActions(this); }

	hasGitActionSection(): boolean { return this.currentGitActions().length > 0; }
	hasFileActionSection(): boolean { return this.currentFileActions().length > 0; }
	shouldRenderExternalEntries(): boolean { return !this.workspaceMode && !this.externalPickerMode; }

	beginCreateFile(): void {
		this.openPending = false;
		this.prefixPending = false;
		this.deletePending = false;
		this.restorePending = false;
		this.workspaceMode = null;
		this.externalPickerMode = null;
		this.createMode = 'file';
		this.createName = '';
	}

	beginCreateDir(): void {
		this.openPending = false;
		this.prefixPending = false;
		this.deletePending = false;
		this.restorePending = false;
		this.workspaceMode = null;
		this.externalPickerMode = null;
		this.createMode = 'dir';
		this.createName = '';
	}

	async executeFileAction(actionId: ExplorerFileActionId): Promise<SidebarCommand[]> {
		switch (actionId) {
			case 'create-file': {
				this.beginCreateFile();
				await this.refresh();
				return [];
			}
			case 'create-dir': {
				this.beginCreateDir();
				await this.refresh();
				return [];
			}
			case 'delete-item': {
				const target = this.selectedItem() ?? (this.lastSelectedItem && this.items.some((i) => i.path === this.lastSelectedItem!.path) ? this.lastSelectedItem : null);
				if (target) {
					const opsState = this.getItemOpsState();
					opsState.selectedItem = () => target;
					this.lastSelectedItem = null;
					return commitDelete(opsState, target.isDir ? 'dir' : 'file');
				}
				this.deletePending = true;
				await this.refresh();
				return [];
			}
			case 'restore-item': {
				return commitRestore(this.getItemOpsState());
			}
			case 'open-workspace': {
				return [{ type: SidebarCommandType.OpenWorkspacePicker }];
			}
			case 'add-external-folder': {
				return [{ type: SidebarCommandType.OpenExternalFolderPicker }];
			}
			case 'remove-external-folder': {
				const target = this.selectedItem() ?? (this.lastSelectedItem && this.items.some((i) => i.path === this.lastSelectedItem!.path) ? this.lastSelectedItem : null);
				if (target && target.scope === 'external') {
					const wsState = this.getWorkspaceState();
					wsState.selectedItem = () => target;
					this.lastSelectedItem = null;
					return removeSelectedExternalEntry(wsState);
				}
				return removeSelectedExternalEntry(this.getWorkspaceState());
			}
			default:
				return [];
		}
	}

	removeSelectedExternalEntry(): Promise<SidebarCommand[]> {
		return removeSelectedExternalEntry(this.getWorkspaceState());
	}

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

	renderLines(innerWidth: number): string[] { return renderLines(this, innerWidth); }
	selectedIndex(): number | null { return selectedIndex(this); }
	currentContentRows(): ExplorerContentRow[] { return currentContentRows(this); }
	nonItemPrefixLineCount(): number { return nonItemPrefixLineCount(this); }
	async handleSelect(index: number): Promise<SidebarCommand[]> { return handleSelect(this, index); }
	previewSelectedItem(): SidebarCommand[] { return previewSelectedItem(this); }
	render(bounds: Rect): string[] { return render(this, bounds); }
}
