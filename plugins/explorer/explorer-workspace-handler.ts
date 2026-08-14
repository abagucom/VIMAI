import * as path from 'path';
import type { SidebarCommand } from '../../src/core/plugins.js';
import {
	EXPLORER_DIRECTORY_LABEL,
	EXPLORER_FILE_LABEL,
	EXPLORER_REMOVED_NOTICE_PREFIX,
	EXPLORER_REMOVE_EXTERNAL_ERROR,
	OPEN_FILE_ADD_TO_OPEN_EDITORS,
	OPEN_FILE_FOCUS,
	WORKSPACE_ERROR_NOTICE_PREFIX,
} from './explorer.constants.js';
import type { ExplorerEntry, ExplorerExternalEntry, ExplorerWorkspaceSnapshot } from './explorer.types.js';

export interface WorkspaceHandlerState {
	selectedItem: () => ExplorerEntry | null;
	workspaceNotice: string;
	renderedPrefixLineCount: number;
	suppressNextSelectEvent: boolean;
	scheduleRefresh: () => Promise<void>;
	externalEntries: ExplorerExternalEntry[];
	expanded: Set<string>;
	workspaceSnapshot: ExplorerWorkspaceSnapshot | null;
	log: (msg: string) => void;
	buildOpenFileCommand: (filePath: string, focus: boolean, addToOpenEditors: boolean) => SidebarCommand[];
	exitExternalPickerMode: (cancelled: boolean) => Promise<void>;
}

export async function removeSelectedExternalEntry(state: WorkspaceHandlerState): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (!item || item.scope !== 'external') {
		state.workspaceNotice = `${WORKSPACE_ERROR_NOTICE_PREFIX} ${EXPLORER_REMOVE_EXTERNAL_ERROR}`;
		state.renderedPrefixLineCount = 0;
		state.suppressNextSelectEvent = true;
		await state.scheduleRefresh();
		return [];
	}

	const externalRootPath = item.externalRootPath ?? item.path;
	const externalEntry = state.externalEntries.find((entry) => entry.path === externalRootPath);
	if (!externalEntry) {
		state.workspaceNotice = `${WORKSPACE_ERROR_NOTICE_PREFIX} ${EXPLORER_REMOVE_EXTERNAL_ERROR}`;
		state.renderedPrefixLineCount = 0;
		state.suppressNextSelectEvent = true;
		await state.scheduleRefresh();
		return [];
	}

	state.externalEntries = state.externalEntries.filter((entry) => entry.path !== externalRootPath);
	for (const expandedPath of Array.from(state.expanded)) {
		if (expandedPath === externalRootPath || expandedPath.startsWith(`${externalRootPath}${path.sep}`)) {
			state.expanded.delete(expandedPath);
		}
	}

	state.workspaceNotice = `${EXPLORER_REMOVED_NOTICE_PREFIX} Removed external ${externalEntry.isDir ? 'dir' : 'file'} ${externalRootPath}`;
	state.renderedPrefixLineCount = 0;
	state.suppressNextSelectEvent = true;
	await state.scheduleRefresh();
	state.log(`removed external ${externalEntry.isDir ? EXPLORER_DIRECTORY_LABEL : EXPLORER_FILE_LABEL} ${externalRootPath}`);
	return [];
}

export async function confirmExternalFileSelection(state: WorkspaceHandlerState): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (!item || item.isDir) return [];

	const liveWorkspaceState = captureLiveWorkspaceState(state);
	addExternalEntry(state, item.path, false);
	await state.exitExternalPickerMode(false);
	restoreLiveWorkspaceState(state, liveWorkspaceState);

	await state.scheduleRefresh();
	state.log(`opened external ${EXPLORER_FILE_LABEL} ${item.path}`);
	return state.buildOpenFileCommand(item.path, OPEN_FILE_FOCUS, OPEN_FILE_ADD_TO_OPEN_EDITORS);
}

export async function confirmExternalFolderSelection(state: WorkspaceHandlerState): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (!item?.isDir) return [];

	const liveWorkspaceState = captureLiveWorkspaceState(state);
	addExternalEntry(state, item.path, true);
	await state.exitExternalPickerMode(false);
	restoreLiveWorkspaceState(state, liveWorkspaceState);
	state.expanded.add(item.path);

	await state.scheduleRefresh();
	state.log(`added external ${EXPLORER_DIRECTORY_LABEL} ${item.path}`);
	return [];
}

export function captureLiveWorkspaceState(state: WorkspaceHandlerState): ExplorerWorkspaceSnapshot {
	if (state.workspaceSnapshot) return state.workspaceSnapshot;
	return {
		roots: [],
		expanded: Array.from(state.expanded),
		selected: 0,
	};
}

export function restoreLiveWorkspaceState(state: WorkspaceHandlerState, snapshot: ExplorerWorkspaceSnapshot): void {
	state.expanded = new Set(snapshot.expanded);
}

export function addExternalEntry(state: WorkspaceHandlerState, targetPath: string, isDir: boolean): void {
	const alreadyTracked = state.externalEntries.some((entry) => entry.path === targetPath && entry.isDir === isDir);
	if (alreadyTracked) return;
	state.externalEntries.push({ path: targetPath, isDir });
}
