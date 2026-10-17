import * as path from 'path';
import { SidebarCommand, SidebarCommandType } from '../../src/plugins-tool-read/plugins.js';
import {
	EXPLORER_DELETE_ERROR_NO_ITEM,
	EXPLORER_DELETE_SUCCESS_PREFIX,
	EXPLORER_DIRECTORY_LABEL,
	EXPLORER_FILE_LABEL,
	EXPLORER_RESTORE_ERROR_NOTHING,
	EXPLORER_RESTORE_SUCCESS_PREFIX,
} from '../plugin-explorer/explorer.constants.js';
import type { ExplorerEntry } from '../plugin-explorer/explorer.types.js';

export interface ItemOpsState {
	createMode: 'file' | 'dir' | null;
	createName: string;
	roots: string[];
	expanded: Set<string>;
	deletedStack: { originalPath: string; trashPath: string; isDir: boolean }[];
	workspaceNotice: string | null;
	renderedPrefixLineCount: number;
	suppressNextSelectEvent: boolean;
	selectedItem: () => ExplorerEntry | null;
	service: any;
	scheduleRefresh: () => Promise<void>;
	log: (msg: string) => void;
	describePath: (p: string) => string;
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
	const createMode = state.createMode;

	try {
		await state.service.createEntry(baseDir, state.createName, createMode === 'dir');
		state.createMode = null;
		state.createName = '';
		await state.scheduleRefresh();
		state.log(`created ${createMode === 'dir' ? EXPLORER_DIRECTORY_LABEL : EXPLORER_FILE_LABEL} ${state.describePath(createdPath)}`);
		if (createMode === 'file') {
			return [{
				type: SidebarCommandType.OpenFile,
				payload: { path: createdPath, focus: true, add_to_open_editors: true },
			}];
		}
		return [];
	} catch (error) {
		state.createMode = null;
		state.createName = '';
		return [{ type: SidebarCommandType.SetError, payload: String(error) }];
	}
}

export async function commitDelete(state: ItemOpsState, mode: 'file' | 'dir'): Promise<SidebarCommand[]> {
	const item = state.selectedItem();
	if (!item) {
		return [{ type: SidebarCommandType.SetError, payload: EXPLORER_DELETE_ERROR_NO_ITEM }];
	}

	const expectedIsDir = mode === 'dir';
	if (item.isDir !== expectedIsDir) {
		return [{ type: SidebarCommandType.SetError, payload: EXPLORER_DELETE_ERROR_NO_ITEM }];
	}

	try {
		const trashPath = await state.service.deleteEntry(item.path);
		state.deletedStack.push({ originalPath: item.path, trashPath, isDir: item.isDir });
		await state.scheduleRefresh();
		state.log(`deleted ${item.isDir ? EXPLORER_DIRECTORY_LABEL : EXPLORER_FILE_LABEL} ${state.describePath(item.path)}`);
		state.workspaceNotice = `${EXPLORER_DELETE_SUCCESS_PREFIX} ${path.basename(item.path)}`;
		state.renderedPrefixLineCount = 0;
		state.suppressNextSelectEvent = true;
		return [];
	} catch (e: any) {
		return [{ type: SidebarCommandType.SetError, payload: e.message }];
	}
}

export async function commitRestore(state: ItemOpsState): Promise<SidebarCommand[]> {
	const entry = state.deletedStack.pop();
	if (!entry) {
		return [{ type: SidebarCommandType.SetError, payload: EXPLORER_RESTORE_ERROR_NOTHING }];
	}

	try {
		await state.service.restoreEntry(entry.trashPath, entry.originalPath);
		await state.scheduleRefresh();
		state.log(`restored ${entry.isDir ? EXPLORER_DIRECTORY_LABEL : EXPLORER_FILE_LABEL} ${state.describePath(entry.originalPath)}`);
		state.workspaceNotice = `${EXPLORER_RESTORE_SUCCESS_PREFIX} ${path.basename(entry.originalPath)}`;
		state.renderedPrefixLineCount = 0;
		state.suppressNextSelectEvent = true;
		return [];
	} catch (e: any) {
		return [{ type: SidebarCommandType.SetError, payload: e.message }];
	}
}
