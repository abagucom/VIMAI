import { InputDispatcher } from '../../../../src/app/events/part1/input-dispatch.js';
import type { Config } from '../../../../src/app/core/entry/config.js';
import { SidebarCommand, SidebarCommandType } from '../../../../src/core/plugins/plugin-mgr/loader/plugins.js';

export interface PickerKeyHandlerState {
	exitWorkspaceMode: (cancelled: boolean) => Promise<void>;
	exitExternalPickerMode: (cancelled: boolean) => Promise<void>;
	commitWorkspaceSave: () => Promise<SidebarCommand[]>;
	workspaceSaveName: string;
	moveSelectionWithoutPreview: (delta: number) => void;
	navigateLeftLocally: () => Promise<void>;
	toggleSelectedDirectoryLocally: () => Promise<void>;
	rebaseIntoSelectedDirectoryLocally: () => Promise<void>;
	handleWorkspaceOpenSecondaryAction: () => Promise<SidebarCommand[]>;
	handleWorkspaceOpenPrimaryAction: () => Promise<SidebarCommand[]>;
	handleExternalFileSecondaryAction: () => Promise<SidebarCommand[]>;
	handleExternalFilePrimaryAction: () => Promise<SidebarCommand[]>;
	confirmExternalFolderSelection: () => Promise<SidebarCommand[]>;
	openPending: boolean;
}

export async function handleWorkspaceSaveKey(
	state: PickerKeyHandlerState,
	ch: string,
	key: any,
	shortcuts: Config['explorer']['shortcuts'],
): Promise<SidebarCommand[]> {
	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
		await state.exitWorkspaceMode(true);
		return [];
	}

	if (key.name === 'enter') {
		return state.commitWorkspaceSave();
	}

	if (key.name === 'backspace') {
		state.workspaceSaveName = state.workspaceSaveName.slice(0, -1);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_up)) {
		state.moveSelectionWithoutPreview(-1);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_down)) {
		state.moveSelectionWithoutPreview(1);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_parent)) {
		await state.navigateLeftLocally();
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_toggle)) {
		await state.toggleSelectedDirectoryLocally();
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open)) {
		await state.rebaseIntoSelectedDirectoryLocally();
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_select) && key.name !== 'enter') {
		await state.rebaseIntoSelectedDirectoryLocally();
		return [];
	}

	if (ch && ch.length === 1) {
		state.workspaceSaveName += ch;
	}

	return [];
}

export async function handleWorkspaceOpenKey(
	state: PickerKeyHandlerState,
	key: any,
	shortcuts: Config['explorer']['shortcuts'],
): Promise<SidebarCommand[]> {
	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
		await state.exitWorkspaceMode(true);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_up)) {
		state.moveSelectionWithoutPreview(-1);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_down)) {
		state.moveSelectionWithoutPreview(1);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_parent)) {
		await state.navigateLeftLocally();
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_toggle)) {
		await state.toggleSelectedDirectoryLocally();
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open)) {
		return state.handleWorkspaceOpenSecondaryAction();
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_select)) {
		return state.handleWorkspaceOpenPrimaryAction();
	}

	return [];
}

export async function handleOpenPendingKey(
	state: PickerKeyHandlerState,
	key: any,
	shortcuts: Config['explorer']['shortcuts'],
): Promise<SidebarCommand[]> {
	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
		state.openPending = false;
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open_file)) {
		state.openPending = false;
		return [{ type: SidebarCommandType.OpenExternalFilePicker }];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open_dir)) {
		state.openPending = false;
		return [{ type: SidebarCommandType.OpenExternalFolderPicker }];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open_workspace)) {
		state.openPending = false;
		return [{ type: SidebarCommandType.OpenWorkspacePicker }];
	}

	return [];
}

export async function handleExternalFilePickerKey(
	state: PickerKeyHandlerState,
	key: any,
	shortcuts: Config['explorer']['shortcuts'],
): Promise<SidebarCommand[]> {
	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
		await state.exitExternalPickerMode(true);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_up)) {
		state.moveSelectionWithoutPreview(-1);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_down)) {
		state.moveSelectionWithoutPreview(1);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_parent)) {
		await state.navigateLeftLocally();
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_toggle)) {
		await state.toggleSelectedDirectoryLocally();
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open)) {
		return state.handleExternalFileSecondaryAction();
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_select)) {
		return state.handleExternalFilePrimaryAction();
	}

	return [];
}

export async function handleExternalFolderPickerKey(
	state: PickerKeyHandlerState,
	key: any,
	shortcuts: Config['explorer']['shortcuts'],
): Promise<SidebarCommand[]> {
	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
		await state.exitExternalPickerMode(true);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_up)) {
		state.moveSelectionWithoutPreview(-1);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_down)) {
		state.moveSelectionWithoutPreview(1);
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_parent)) {
		await state.navigateLeftLocally();
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_toggle)) {
		await state.toggleSelectedDirectoryLocally();
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open)) {
		await state.rebaseIntoSelectedDirectoryLocally();
		return [];
	}

	if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_select)) {
		return state.confirmExternalFolderSelection();
	}

	return [];
}
