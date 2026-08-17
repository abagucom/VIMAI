import type { ExternalPickerMode } from '../../core/explorer.types.js';
import type { WorkspaceActionsState } from '../workspace/explorer-workspace-actions.js';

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

export async function beginExternalFilePicker(state: WorkspaceActionsState, browserRoot: string): Promise<void> {
	await enterExternalPickerMode(state, 'file', browserRoot);
}

export async function beginExternalFolderPicker(state: WorkspaceActionsState, browserRoot: string): Promise<void> {
	await enterExternalPickerMode(state, 'folder', browserRoot);
}

export async function startExternalFilePickerMode(state: WorkspaceActionsState): Promise<any> {
	state.externalPickerMode = 'file';
	state.workspaceSnapshot = { roots: [...state.roots], expanded: Array.from(state.expanded), selected: state.selected };
	state.workspaceNotice = null;
	await state.scheduleRefresh();
	return [];
}

export async function startExternalFolderPickerMode(state: WorkspaceActionsState): Promise<any> {
	state.externalPickerMode = 'folder';
	state.workspaceSnapshot = { roots: [...state.roots], expanded: Array.from(state.expanded), selected: state.selected };
	state.workspaceNotice = null;
	await state.scheduleRefresh();
	return [];
}

export async function exitExternalPickerMode(state: WorkspaceActionsState, restoreSnapshot: boolean): Promise<void> {
	const snapshot = state.workspaceSnapshot;
	state.externalPickerMode = null;
	state.workspaceSnapshot = null;
	state.renderedPrefixLineCount = 0;
	if (restoreSnapshot && snapshot) {
		state.roots = [...snapshot.roots];
		state.expanded = new Set(snapshot.expanded);
		state.selected = snapshot.selected;
	}
	await state.scheduleRefresh();
}
