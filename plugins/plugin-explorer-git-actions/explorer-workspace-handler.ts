import * as path from 'path';
import { SidebarCommand } from '../../src/plugins-tool-read/plugins.js';
import {
	EXPLORER_REMOVE_EXTERNAL_ERROR,
	EXPLORER_REMOVED_NOTICE_PREFIX,
	OPEN_FILE_ADD_TO_OPEN_EDITORS,
	OPEN_FILE_FOCUS,
	WORKSPACE_ERROR_NOTICE_PREFIX,
} from '../plugin-explorer/explorer.constants.js';
import type { ExplorerEntry, ExplorerWorkspaceSnapshot } from '../plugin-explorer/explorer.types.js';

export interface WorkspaceHandlerState {
	selectedItem: () => ExplorerEntry | null;
	workspaceNotice: string;
	renderedPrefixLineCount: number;
	suppressNextSelectEvent: boolean;
	scheduleRefresh: () => Promise<void>;
	externalEntries: { path: string; isDir: boolean }[];
	expanded: Set<string>;
	roots: string[];
	selected: number;
	workspaceSnapshot: any;
	buildOpenFileCommand: (filePath: string, focus: boolean, addToOpenEditors: boolean) => SidebarCommand[];
	exitExternalPickerMode: (restoreSnapshot: boolean) => Promise<void>;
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
	return [];
}

export async function confirmExternalFileSelection(state: WorkspaceHandlerState): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (!item || item.isDir) return [];

	const liveWorkspaceState = captureLiveWorkspaceState(state);
	addExternalEntry(state, item.path, false);
	await state.exitExternalPickerMode(false);
	restoreLiveWorkspaceState(state, liveWorkspaceState);
	state.suppressNextSelectEvent = true;

	await state.scheduleRefresh();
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
	state.suppressNextSelectEvent = true;

	await state.scheduleRefresh();
	return [];
}

export function captureLiveWorkspaceState(state: WorkspaceHandlerState): ExplorerWorkspaceSnapshot {
	if (state.workspaceSnapshot) return state.workspaceSnapshot;
	return {
		roots: [...state.roots],
		expanded: Array.from(state.expanded),
		selected: state.selected,
	};
}

export function restoreLiveWorkspaceState(state: WorkspaceHandlerState, snapshot: ExplorerWorkspaceSnapshot): void {
	state.roots = [...snapshot.roots];
	state.expanded = new Set(snapshot.expanded);
	state.selected = snapshot.selected;
}

export function addExternalEntry(state: WorkspaceHandlerState, entryPath: string, isDir: boolean): void {
	if (!state.externalEntries.some((entry) => entry.path === entryPath)) {
		state.externalEntries.push({ path: entryPath, isDir });
	}
}
