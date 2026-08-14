import * as path from 'path';
import { SidebarCommand, SidebarCommandType } from '../../src/core/plugins.js';
import {
	EXPLORER_DELETE_ERROR_NO_ITEM,
	EXPLORER_DELETE_SUCCESS_PREFIX,
	EXPLORER_DIRECTORY_LABEL,
	EXPLORER_FILE_LABEL,
	EXPLORER_RESTORE_ERROR_NOTHING,
	EXPLORER_RESTORE_SUCCESS_PREFIX,
	OPEN_FILE_ADD_TO_OPEN_EDITORS,
	OPEN_FILE_FOCUS,
} from './explorer.constants.js';
import type { ExplorerEntry } from './explorer.types.js';

export interface ItemOpsState {
	createMode: 'file' | 'dir' | null;
	createName: string;
	roots: string[];
	expanded: Set<string>;
	deletedPaths: { path: string; isDir: boolean; rootIndex: number }[];
	workspaceNotice: string | null;
	selectedItem: () => ExplorerEntry | null;
	service: any;
	scheduleRefresh: () => Promise<void>;
	log: (msg: string) => void;
	buildOpenFileCommand: (filePath: string, focus: boolean, addToOpenEditors: boolean) => SidebarCommand[];
}

export async function commitCreate(state: ItemOpsState): Promise<SidebarCommand[]> {
	const currentName = state.createName;
	if (!currentName || currentName.includes('/')) {
		const error = !currentName ? 'Name cannot be empty' : 'Name cannot contain slashes';
		state.createMode = null;
		state.createName = '';
		return [{ type: SidebarCommandType.SetError, payload: error }];
	}
	const item = state.selectedItem();
	const baseDir = item && item.isDir ? item.path : state.roots[0];
	const createdPath = path.join(baseDir, state.createName);

	try {
		if (state.createMode === 'dir') {
			await state.service.createDirectory(createdPath);
			state.expanded.add(baseDir);
			state.log(`created directory ${createdPath}`);
		} else {
			await state.service.createFile(createdPath);
			state.expanded.add(baseDir);
			state.log(`created file ${createdPath}`);
		}
		const mode = state.createMode;
		state.createMode = null;
		state.createName = '';
		await state.scheduleRefresh();
		if (mode === 'file') {
			return state.buildOpenFileCommand(createdPath, OPEN_FILE_FOCUS, OPEN_FILE_ADD_TO_OPEN_EDITORS);
		}
	} catch (error) {
		state.createMode = null;
		state.createName = '';
		return [{ type: SidebarCommandType.SetError, payload: String(error) }];
	}
	return [];
}

export async function commitDelete(state: ItemOpsState, mode: 'file' | 'dir'): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (!item) {
		return [{ type: SidebarCommandType.SetError, payload: EXPLORER_DELETE_ERROR_NO_ITEM }];
	}
	if (mode === 'file' && item.isDir) {
		return [{ type: SidebarCommandType.SetError, payload: 'Selected item is a directory.' }];
	}
	if (mode === 'dir' && !item.isDir) {
		return [{ type: SidebarCommandType.SetError, payload: 'Selected item is a file.' }];
	}
	try {
		await state.service.deleteItem(item.path);
		state.deletedPaths.push({ path: item.path, isDir: item.isDir, rootIndex: item.rootIndex });
		state.workspaceNotice = `${EXPLORER_DELETE_SUCCESS_PREFIX} ${item.path}`;
		await state.scheduleRefresh();
		state.log(`deleted ${item.isDir ? EXPLORER_DIRECTORY_LABEL : EXPLORER_FILE_LABEL} ${item.path}`);
	} catch (error) {
		return [{ type: SidebarCommandType.SetError, payload: String(error) }];
	}
	return [];
}

export async function commitRestore(state: ItemOpsState): Promise<SidebarCommand[]> {
	const lastDeleted = state.deletedPaths.pop();
	if (!lastDeleted) {
		return [{ type: SidebarCommandType.SetError, payload: EXPLORER_RESTORE_ERROR_NOTHING }];
	}
	try {
		await state.service.restoreItem(lastDeleted.path, lastDeleted.isDir);
		state.workspaceNotice = `${EXPLORER_RESTORE_SUCCESS_PREFIX} ${lastDeleted.path}`;
		await state.scheduleRefresh();
		state.log(`restored ${lastDeleted.isDir ? EXPLORER_DIRECTORY_LABEL : EXPLORER_FILE_LABEL} ${lastDeleted.path}`);
	} catch (error) {
		return [{ type: SidebarCommandType.SetError, payload: String(error) }];
	}
	return [];
}
