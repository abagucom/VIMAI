import * as path from 'path';
import { SidebarCommand, SidebarCommandType } from '../../src/core/plugins.js';
import { WORKSPACE_SHORTCUT_EXTENSION } from '../../src/core/workspace-shortcut.js';
import {
	WORKSPACE_EMPTY_NAME_ERROR,
	WORKSPACE_ERROR_NOTICE_PREFIX,
	WORKSPACE_FILE_LABEL,
	WORKSPACE_SAVED_NOTICE_PREFIX,
	WORKSPACE_SELECTION_ERROR,
	WORKSPACE_SLASH_ERROR,
} from './explorer.constants.js';

import type { ExplorerEntry, ExplorerExternalEntry, ExplorerWorkspaceSnapshot, ExternalPickerMode, WorkspaceMode } from './explorer.types.js';
import { confirmExternalFileSelection } from './explorer-workspace-handler.js';

export interface WorkspaceActionsState {
	workspaceMode: WorkspaceMode | null;
	workspaceSaveName: string;
	workspaceSnapshot: ExplorerWorkspaceSnapshot | null;
	workspaceNotice: string | null;
	externalPickerMode: ExternalPickerMode | null;
	roots: string[];
	expanded: Set<string>;
	selected: number;
	externalEntries: ExplorerExternalEntry[];
	createMode: 'file' | 'dir' | null;
	createName: string;
	openPending: boolean;
	prefixPending: boolean;
	deletePending: boolean;
	restorePending: boolean;
	renderedPrefixLineCount: number;
	suppressNextSelectEvent: boolean;
	scheduleRefresh: () => Promise<void>;
	log: (msg: string) => void;
	describePath: (p: string) => string;
	selectedItem: () => ExplorerEntry | null;
	currentWorkspaceRoot: () => string;
	service: any;
	getWorkspaceState: () => any;
}

export async function enterWorkspaceMode(state: WorkspaceActionsState, mode: WorkspaceMode, browserRoot: string, defaultFileName: string): Promise<void> {
	if (!state.workspaceSnapshot) {
		state.workspaceSnapshot = {
			roots: [...state.roots],
			expanded: Array.from(state.expanded),
			selected: state.selected,
		};
	}

	state.workspaceMode = mode;
	state.workspaceSaveName = defaultFileName;
	state.workspaceNotice = '';
	state.renderedPrefixLineCount = 0;
	state.createMode = null;
	state.createName = '';
	state.openPending = false;
	state.prefixPending = false;
	state.deletePending = false;
	state.restorePending = false;
	state.externalPickerMode = null;
	state.roots = [browserRoot];
	state.expanded.clear();
	state.selected = mode === 'save' ? -1 : 0;
	await state.scheduleRefresh();
}

export async function enterExternalPickerMode(state: WorkspaceActionsState, mode: ExternalPickerMode, browserRoot: string): Promise<void> {
	if (!state.workspaceSnapshot) {
		state.workspaceSnapshot = {
			roots: [...state.roots],
			expanded: Array.from(state.expanded),
			selected: state.selected,
		};
	}

	state.workspaceMode = null;
	state.externalPickerMode = mode;
	state.workspaceNotice = '';
	state.renderedPrefixLineCount = 0;
	state.createMode = null;
	state.createName = '';
	state.openPending = false;
	state.prefixPending = false;
	state.deletePending = false;
	state.restorePending = false;
	state.roots = [browserRoot];
	state.expanded.clear();
	state.selected = 0;
	await state.scheduleRefresh();
}

export async function beginWorkspaceShortcutSave(state: WorkspaceActionsState, browserRoot: string, defaultFileName: string): Promise<void> {
	await enterWorkspaceMode(state, 'save', browserRoot, defaultFileName);
}

export async function beginWorkspaceShortcutOpen(state: WorkspaceActionsState, browserRoot: string): Promise<void> {
	await enterWorkspaceMode(state, 'open', browserRoot, '');
}

export async function beginExternalFilePicker(state: WorkspaceActionsState, browserRoot: string): Promise<void> {
	await enterExternalPickerMode(state, 'file', browserRoot);
}

export async function beginExternalFolderPicker(state: WorkspaceActionsState, browserRoot: string): Promise<void> {
	await enterExternalPickerMode(state, 'folder', browserRoot);
}

export async function completeWorkspaceShortcutSave(state: WorkspaceActionsState, savedPath: string): Promise<void> {
	state.workspaceNotice = `${WORKSPACE_SAVED_NOTICE_PREFIX} Workspace saved to ${savedPath}.`;
	state.renderedPrefixLineCount = 0;
	state.suppressNextSelectEvent = true;

	if (state.workspaceMode === 'save') {
		await exitWorkspaceMode(state, true);
		return;
	}

	await state.scheduleRefresh();
}

export async function failWorkspaceShortcutSave(state: WorkspaceActionsState, message: string): Promise<void> {
	state.workspaceNotice = `${WORKSPACE_ERROR_NOTICE_PREFIX} ${message}`;
	state.renderedPrefixLineCount = 0;
	state.suppressNextSelectEvent = true;
	await state.scheduleRefresh();
}

export async function startWorkspaceSaveMode(state: WorkspaceActionsState): Promise<SidebarCommand[]> {
	state.workspaceMode = 'save';
	state.workspaceSaveName = '';
	state.workspaceSnapshot = { roots: [...state.roots], expanded: Array.from(state.expanded), selected: state.selected };
	state.workspaceNotice = null;
	await state.scheduleRefresh();
	return [];
}

export async function startWorkspaceOpenMode(state: WorkspaceActionsState): Promise<SidebarCommand[]> {
	state.workspaceMode = 'open';
	state.workspaceSnapshot = { roots: [...state.roots], expanded: Array.from(state.expanded), selected: state.selected };
	state.workspaceNotice = null;
	await state.scheduleRefresh();
	return [];
}

export async function exitWorkspaceMode(state: WorkspaceActionsState, cancelled: boolean): Promise<void> {
	state.workspaceMode = null;
	state.workspaceSaveName = '';
	if (cancelled && state.workspaceSnapshot) {
		state.roots = [...state.workspaceSnapshot.roots];
		state.expanded = new Set(state.workspaceSnapshot.expanded);
		state.selected = state.workspaceSnapshot.selected;
	}
	state.workspaceSnapshot = null;
	await state.scheduleRefresh();
}

export async function startExternalFilePickerMode(state: WorkspaceActionsState): Promise<SidebarCommand[]> {
	state.externalPickerMode = 'file';
	state.workspaceSnapshot = { roots: [...state.roots], expanded: Array.from(state.expanded), selected: state.selected };
	state.workspaceNotice = null;
	await state.scheduleRefresh();
	return [];
}

export async function startExternalFolderPickerMode(state: WorkspaceActionsState): Promise<SidebarCommand[]> {
	state.externalPickerMode = 'folder';
	state.workspaceSnapshot = { roots: [...state.roots], expanded: Array.from(state.expanded), selected: state.selected };
	state.workspaceNotice = null;
	await state.scheduleRefresh();
	return [];
}

export async function exitExternalPickerMode(state: WorkspaceActionsState, cancelled: boolean): Promise<void> {
	state.externalPickerMode = null;
	if (cancelled && state.workspaceSnapshot) {
		state.roots = [...state.workspaceSnapshot.roots];
		state.expanded = new Set(state.workspaceSnapshot.expanded);
		state.selected = state.workspaceSnapshot.selected;
	}
	state.workspaceSnapshot = null;
	await state.scheduleRefresh();
}

function workspaceFileName(name: string): string {
	return name.endsWith(WORKSPACE_SHORTCUT_EXTENSION) ? name : `${name}${WORKSPACE_SHORTCUT_EXTENSION}`;
}

export async function commitWorkspaceSave(state: WorkspaceActionsState): Promise<SidebarCommand[]> {
	const currentName = state.workspaceSaveName.trim();
	if (!currentName) {
		return [{ type: SidebarCommandType.SetError, payload: WORKSPACE_EMPTY_NAME_ERROR }];
	}

	if (currentName.includes('/') || currentName.includes('\\')) {
		return [{ type: SidebarCommandType.SetError, payload: WORKSPACE_SLASH_ERROR }];
	}

	const targetPath = path.join(state.currentWorkspaceRoot(), workspaceFileName(currentName));
	state.suppressNextSelectEvent = true;
	state.log(`saving ${WORKSPACE_FILE_LABEL} ${state.describePath(targetPath)}`);
	return [{ type: SidebarCommandType.SaveWorkspaceFile, payload: { path: targetPath } }];
}

export function openSelectedWorkspaceFile(state: WorkspaceActionsState): SidebarCommand[] {
	const item = state.selectedItem();
	if (!item || item.isDir) {
		return [];
	}

	if (!item.path.endsWith(WORKSPACE_SHORTCUT_EXTENSION)) {
		return [{ type: SidebarCommandType.SetError, payload: WORKSPACE_SELECTION_ERROR }];
	}

	state.log(`opening ${WORKSPACE_FILE_LABEL} ${state.describePath(item.path)}`);
	return [{ type: SidebarCommandType.OpenWorkspaceFile, payload: { path: item.path } }];
}

export async function handleWorkspaceOpenPrimaryAction(state: WorkspaceActionsState): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (!item) {
		return [];
	}

	if (item.isDir) {
		await rebaseIntoSelectedDirectoryLocally(state);
		return [];
	}

	return openSelectedWorkspaceFile(state);
}

export async function handleWorkspaceOpenSecondaryAction(state: WorkspaceActionsState): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (!item) {
		return [];
	}

	if (item.isDir) {
		await toggleSelectedDirectoryLocally(state);
		return [];
	}

	return openSelectedWorkspaceFile(state);
}

export async function handleExternalFilePrimaryAction(state: WorkspaceActionsState): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (!item) {
		return [];
	}

	if (item.isDir) {
		await rebaseIntoSelectedDirectoryLocally(state);
		return [];
	}

	return confirmExternalFileSelection(state.getWorkspaceState());
}

export async function handleExternalFileSecondaryAction(state: WorkspaceActionsState): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (!item) {
		return [];
	}

	if (item.isDir) {
		await toggleSelectedDirectoryLocally(state);
		return [];
	}

	return confirmExternalFileSelection(state.getWorkspaceState());
}

export async function toggleSelectedDirectoryLocally(state: WorkspaceActionsState): Promise<void> {
	const item = state.selectedItem();
	if (!item || !item.isDir) return;
	if (state.expanded.has(item.path)) {
		state.expanded.delete(item.path);
	} else {
		state.expanded.add(item.path);
	}
	await state.scheduleRefresh();
}

export async function rebaseIntoSelectedDirectoryLocally(state: WorkspaceActionsState): Promise<void> {
	const item = state.selectedItem();
	if (!item || !item.isDir) return;
	state.roots = [item.path];
	state.selected = 0;
	await state.scheduleRefresh();
}

export async function navigateLeftLocally(state: WorkspaceActionsState): Promise<void> {
	const item = state.selectedItem();
	if (item && item.isDir && state.expanded.has(item.path)) {
		state.expanded.delete(item.path);
		await state.scheduleRefresh();
		return;
	}
	const parentDir = path.dirname(state.roots[0]);
	state.roots = [parentDir];
	state.selected = 0;
	await state.scheduleRefresh();
}
