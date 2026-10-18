import * as path from 'path';
import type { Config } from '../../src/app/app-entry/config.js';
import { SidebarCommand, SidebarCommandType } from '../../src/plugins-tool-read/plugins.js';
import { OPEN_FILE_ADD_TO_OPEN_EDITORS, OPEN_FILE_FOCUS, PREVIEW_FILE_ADD_TO_OPEN_EDITORS, PREVIEW_FILE_FOCUS } from '../plugin-explorer/explorer.constants.js';
import type { ExplorerEntry } from '../plugin-explorer/explorer.types.js';
import { executeGitAction, toggleStagedFileSelection, unstageSelectedStagedFiles } from '../plugin-explorer-git/explorer-git-handler.js';

export interface SelectionState {
	selected: number;
	items: ExplorerEntry[];
	expanded: Set<string>;
	roots: string[];
	stagedFilesExpanded?: boolean;
	suppressNextSelectEvent?: boolean;
	directoryTransitionInFlight?: boolean;
	currentSelectableCount: () => number;
	selectedItem: () => ExplorerEntry | null;
	selectedGitAction: () => any;
	selectedStagedFilePath: () => string | null;
	selectedFileAction?: () => any;
	executeFileAction?: (actionId: any) => Promise<SidebarCommand[]>;
	getGitState: () => any;
	scheduleRefresh: () => Promise<void>;
	buildOpenFileCommand: (filePath: string, focus: boolean, addToOpenEditors: boolean) => SidebarCommand[];
	log?: (msg: string) => void;
	describePath?: (p: string) => string;
}

export async function runDirectoryTransition<T>(state: SelectionState, action: () => Promise<T>, fallback: T): Promise<T> {
	if (state.directoryTransitionInFlight) {
		return fallback;
	}
	state.directoryTransitionInFlight = true;
	const result = await action();
	state.directoryTransitionInFlight = false;
	return result;
}

export function previewSelectedItem(state: SelectionState): SidebarCommand[] {
	if (state.selectedGitAction() || state.selectedStagedFilePath() || state.selectedFileAction?.()) {
		return [];
	}

	const item = state.selectedItem();
	if (!item) {
		return [];
	}

	if (item.isDir) {
		state.log?.(`${state.describePath?.(item.path) ?? item.path} is selectable`);
		return [];
	}

	return state.buildOpenFileCommand(item.path, PREVIEW_FILE_FOCUS, PREVIEW_FILE_ADD_TO_OPEN_EDITORS);
}

export async function moveSelection(state: SelectionState, delta: number): Promise<SidebarCommand[]> {
	const selectableCount = state.currentSelectableCount();
	if (selectableCount === 0) return [];
	state.selected = state.selected < 0
		? (delta > 0 ? 0 : selectableCount - 1)
		: (state.selected + delta + selectableCount) % selectableCount;
	return previewSelectedItem(state);
}

export function moveSelectionWithoutPreview(state: SelectionState, delta: number): void {
	const selectableCount = state.currentSelectableCount();
	if (selectableCount === 0) return;
	state.selected = state.selected < 0
		? (delta > 0 ? 0 : selectableCount - 1)
		: (state.selected + delta + selectableCount) % selectableCount;
}

export async function handleNavigateLeft(state: SelectionState): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (item?.isDir && state.expanded.has(item.path)) {
		state.expanded.delete(item.path);
		await state.scheduleRefresh();
		return [];
	}

	if (item?.scope === 'external') {
		return handleExternalNavigateLeft(state, item);
	}

	const currentRoot = state.roots[0];
	if (!currentRoot) return [];
	const parentPath = path.dirname(currentRoot);
	if (parentPath === currentRoot) return [];

	return runDirectoryTransition(state, async () => {
		state.roots = [parentPath];
		state.expanded.clear();
		state.selected = 0;
		state.suppressNextSelectEvent = true;
		await state.scheduleRefresh();
		return [{ type: SidebarCommandType.SetWorkspacePath, payload: parentPath }];
	}, []);
}

export async function handleExternalNavigateLeft(state: SelectionState, item: ExplorerEntry): Promise<SidebarCommand[]> {
	const parentPath = path.dirname(item.path);
	if (item.depth > 0 || (item.externalRootPath && item.path !== item.externalRootPath)) {
		const parentIndex = state.items.findIndex((candidate) => candidate.path === parentPath && candidate.isDir && candidate.scope === 'external');
		if (parentIndex >= 0) {
			state.selected = parentIndex;
			return [];
		}
	}
	return [];
}

export async function toggleSelectedDirectory(state: SelectionState): Promise<SidebarCommand[]> {
	const stagedFilePath = state.selectedStagedFilePath();
	if (stagedFilePath) {
		toggleStagedFileSelection(state.getGitState(), stagedFilePath);
		return [];
	}

	const selectedGitAction = state.selectedGitAction();
	if (selectedGitAction?.id === 'staged-files') {
		state.stagedFilesExpanded = !state.stagedFilesExpanded;
		await state.scheduleRefresh();
		return [];
	}

	const item = state.selectedItem();
	if (!item || !item.isDir) return [];
	if (state.expanded.has(item.path)) {
		state.expanded.delete(item.path);
	} else {
		state.expanded.add(item.path);
	}
	await state.scheduleRefresh();
	return [];
}

export async function handleRight(state: SelectionState, config: Config): Promise<SidebarCommand[]> {
	const stagedFilePath = state.selectedStagedFilePath();
	if (stagedFilePath) {
		return [];
	}
	const selectedGitAction = state.selectedGitAction();
	if (selectedGitAction) {
		if (selectedGitAction.id === 'staged-files') {
			if (!state.stagedFilesExpanded) {
				state.stagedFilesExpanded = true;
				await state.scheduleRefresh();
			}
			return [];
		}
		return executeGitAction(state.getGitState(), selectedGitAction.id, config);
	}

	const selectedFileAction = state.selectedFileAction?.();
	if (selectedFileAction) {
		return state.executeFileAction ? state.executeFileAction(selectedFileAction.id) : [];
	}

	const item = state.selectedItem();
	if (!item) return [];
	if (item.isDir) {
		if (!state.expanded.has(item.path)) {
			state.expanded.add(item.path);
			await state.scheduleRefresh();
		}
		return [];
	}
	return state.buildOpenFileCommand(item.path, PREVIEW_FILE_FOCUS, OPEN_FILE_ADD_TO_OPEN_EDITORS);
}

export async function handleSelectedItem(state: SelectionState, config: Config): Promise<SidebarCommand[]> {
	const stagedFilePath = state.selectedStagedFilePath();
	if (stagedFilePath) return unstageSelectedStagedFiles(state.getGitState());

	const selectedGitAction = state.selectedGitAction();
	if (selectedGitAction) {
		if (selectedGitAction.id === 'staged-files') {
			state.stagedFilesExpanded = !state.stagedFilesExpanded;
			await state.scheduleRefresh();
			return [];
		}
		return executeGitAction(state.getGitState(), selectedGitAction.id, config);
	}

	const selectedFileAction = state.selectedFileAction?.();
	if (selectedFileAction) {
		return state.executeFileAction ? state.executeFileAction(selectedFileAction.id) : [];
	}

	const item = state.selectedItem();
	if (!item) return [];
	if (item.isDir) {
		if (item.scope === 'external') {
			return toggleSelectedDirectory(state);
		}
		return runDirectoryTransition(state, async () => {
			state.roots = [item.path];
			state.expanded.clear();
			state.selected = 0;
			state.suppressNextSelectEvent = true;
			await state.scheduleRefresh();
			return [{ type: SidebarCommandType.SetWorkspacePath, payload: item.path }];
		}, []);
	}
	return state.buildOpenFileCommand(item.path, OPEN_FILE_FOCUS, OPEN_FILE_ADD_TO_OPEN_EDITORS);
}
