import { InputDispatcher } from '../../../../src/app/events/part1/input-dispatch.js';
import type { Config } from '../../../../src/app/core/entry/config.js';
import { SidebarCommand } from '../../../../src/core/plugins/plugin-mgr/loader/plugins.js';
import { commitCreate, commitDelete, commitRestore } from './explorer-item-ops.js';
import {
	handleExternalFilePickerKey,
	handleExternalFolderPickerKey,
	handleOpenPendingKey,
	handleWorkspaceOpenKey,
	handleWorkspaceSaveKey,
} from '../picker/explorer-picker-keys.js';

import {
	handleNavigateLeft,
	handleRight,
	handleSelectedItem,
	moveSelection,
	toggleSelectedDirectory,
} from '../../view/state/part1/explorer-selection.js';
import { removeSelectedExternalEntry } from '../workspace/explorer-workspace-handler.js';

export async function dispatchExplorerKey(
	plugin: any,
	ch: string,
	key: any,
	config: Config,
): Promise<SidebarCommand[]> {
	const shortcuts = config.explorer.shortcuts;

	if (plugin.workspaceMode === 'save') return handleWorkspaceSaveKey(plugin.getPickerKeyState(), ch, key, shortcuts);
	if (plugin.workspaceMode === 'open') return handleWorkspaceOpenKey(plugin.getPickerKeyState(), key, shortcuts);
	if (plugin.externalPickerMode === 'file') return handleExternalFilePickerKey(plugin.getPickerKeyState(), key, shortcuts);
	if (plugin.externalPickerMode === 'folder') return handleExternalFolderPickerKey(plugin.getPickerKeyState(), key, shortcuts);
	if (plugin.openPending) return handleOpenPendingKey(plugin.getPickerKeyState(), key, shortcuts);

	if (plugin.createMode) {
		if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
			plugin.createMode = null;
			plugin.createName = '';
		} else if (key.name === 'enter') {
			return commitCreate(plugin.getItemOpsState());
		} else if (key.name === 'backspace') {
			plugin.createName = plugin.createName.slice(0, -1);
		} else if (ch && ch.length === 1) {
			plugin.createName += ch;
		}
		return [];
	}

	if (plugin.deletePending) {
		if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_delete_file)) {
			plugin.deletePending = false;
			return commitDelete(plugin.getItemOpsState(), 'file');
		} else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_delete_dir)) {
			plugin.deletePending = false;
			return commitDelete(plugin.getItemOpsState(), 'dir');
		} else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
			plugin.deletePending = false;
		}
		return [];
	}

	if (plugin.restorePending) {
		if (
			InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_restore_file) ||
			InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_restore_dir)
		) {
			plugin.restorePending = false;
			return commitRestore(plugin.getItemOpsState());
		} else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
			plugin.restorePending = false;
		}
		return [];
	}

	if (plugin.prefixPending) {
		if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_create_file)) {
			plugin.createMode = 'file';
			plugin.prefixPending = false;
		} else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_create_dir)) {
			plugin.createMode = 'dir';
			plugin.prefixPending = false;
		} else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
			plugin.prefixPending = false;
		}
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_create_dir_prefix)) {
		plugin.openPending = false;
		plugin.deletePending = false;
		plugin.restorePending = false;
		plugin.prefixPending = true;
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_delete_prefix)) {
		plugin.openPending = false;
		plugin.prefixPending = false;
		plugin.restorePending = false;
		plugin.deletePending = true;
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_restore_prefix)) {
		plugin.openPending = false;
		plugin.prefixPending = false;
		plugin.deletePending = false;
		plugin.restorePending = true;
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open_prefix)) {
		plugin.prefixPending = false;
		plugin.deletePending = false;
		plugin.restorePending = false;
		plugin.openPending = true;
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_up)) return moveSelection(plugin.getSelectionState(), -1);
	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_down)) return moveSelection(plugin.getSelectionState(), 1);
	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_parent)) return handleNavigateLeft(plugin.getSelectionState());
	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_toggle)) return toggleSelectedDirectory(plugin.getSelectionState());
	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_remove_external)) return removeSelectedExternalEntry(plugin.getWorkspaceState());
	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open)) return handleRight(plugin.getSelectionState(), config);
	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_select)) return handleSelectedItem(plugin.getSelectionState(), config);

	return [];
}
