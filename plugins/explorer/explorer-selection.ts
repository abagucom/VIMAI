import * as path from 'path';
import type { Config } from '../../src/core/config.js';
import { SidebarCommand, SidebarCommandType } from '../../src/core/plugins.js';
import { OPEN_FILE_ADD_TO_OPEN_EDITORS, OPEN_FILE_FOCUS, PREVIEW_FILE_ADD_TO_OPEN_EDITORS, PREVIEW_FILE_FOCUS } from './explorer.constants.js';
import type { ExplorerEntry } from './explorer.types.js';
import { executeGitAction, toggleStagedFileSelection, unstageSelectedStagedFiles } from './explorer-git-handler.js';

export interface SelectionState {
	selected: number;
	items: ExplorerEntry[];
	expanded: Set<string>;
	roots: string[];
	currentSelectableCount: () => number;
	selectedItem: () => ExplorerEntry | null;
	selectedGitAction: () => any;
	selectedStagedFilePath: () => string | null;
	getGitState: () => any;
	scheduleRefresh: () => Promise<void>;
	buildOpenFileCommand: (filePath: string, focus: boolean, addToOpenEditors: boolean) => SidebarCommand[];
}

export async function moveSelection(state: SelectionState, delta: number): Promise<SidebarCommand[]> {
	state.selected = Math.max(0, Math.min(state.currentSelectableCount() - 1, state.selected + delta));
	const item = state.selectedItem();
	if (item && !item.isDir) {
		return state.buildOpenFileCommand(item.path, PREVIEW_FILE_FOCUS, PREVIEW_FILE_ADD_TO_OPEN_EDITORS);
	}
	return [];
}

export function moveSelectionWithoutPreview(state: SelectionState, delta: number): void {
	state.selected = Math.max(0, Math.min(state.currentSelectableCount() - 1, state.selected + delta));
}

export async function handleNavigateLeft(state: SelectionState): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (item?.scope === 'external') return handleExternalNavigateLeft(state, item);
	if (item && item.isDir && state.expanded.has(item.path)) {
		state.expanded.delete(item.path);
		await state.scheduleRefresh();
		return [];
	}
	if (item && item.depth > 0) {
		const parentPath = path.dirname(item.path);
		const parentIndex = state.items.findIndex((candidate) => candidate.path === parentPath && candidate.isDir);
		if (parentIndex >= 0) {
			state.selected = parentIndex;
			return [];
		}
	}
	if (item && item.depth === 0) {
		return [{ type: SidebarCommandType.SetWorkspacePath, payload: path.dirname(state.roots[0]) }];
	}
	return [];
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
	const action = state.selectedGitAction();
	if (action) return executeGitAction(state.getGitState(), action.id, config);
	const stagedFilePath = state.selectedStagedFilePath();
	if (stagedFilePath) {
		toggleStagedFileSelection(state.getGitState(), stagedFilePath);
		return [];
	}
	const item = state.selectedItem();
	if (!item) return [];
	if (item.isDir) {
		return [{ type: SidebarCommandType.SetWorkspacePath, payload: item.path }];
	}
	return state.buildOpenFileCommand(item.path, OPEN_FILE_FOCUS, OPEN_FILE_ADD_TO_OPEN_EDITORS);
}

export async function handleSelectedItem(state: SelectionState, config: Config): Promise<SidebarCommand[]> {
	const action = state.selectedGitAction();
	if (action) return executeGitAction(state.getGitState(), action.id, config);
	const stagedFilePath = state.selectedStagedFilePath();
	if (stagedFilePath) return unstageSelectedStagedFiles(state.getGitState());
	const item = state.selectedItem();
	if (!item) return [];
	if (item.isDir) return toggleSelectedDirectory(state);
	return state.buildOpenFileCommand(item.path, OPEN_FILE_FOCUS, OPEN_FILE_ADD_TO_OPEN_EDITORS);
}
