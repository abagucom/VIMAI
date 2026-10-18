import type { GitHandlerState } from '../plugin-explorer-git/explorer-git-handler.js';
import type { ItemOpsState } from '../plugin-explorer-actions/explorer-item-ops.js';
import type { PickerKeyHandlerState } from '../plugin-explorer-actions/explorer-picker-keys.js';
import type { SelectionState } from './explorer-selection.js';
import type { WorkspaceActionsState } from '../plugin-explorer-actions/explorer-workspace-actions.js';
import { confirmExternalFolderSelection, type WorkspaceHandlerState } from '../plugin-explorer-git-actions/explorer-workspace-handler.js';

export function getGitState(plugin: any): GitHandlerState {
	return {
		gitActionRunner: plugin.gitActionRunner,
		service: plugin.service,
		selectedStagedFiles: plugin.selectedStagedFiles,
		get stagedFiles() { return plugin.stagedFiles; },
		set stagedFiles(val) { plugin.stagedFiles = val; },
		get stagedFilesExpanded() { return plugin.stagedFilesExpanded; },
		set stagedFilesExpanded(val) { plugin.stagedFilesExpanded = val; },
		gitActionMessages: plugin.gitActionMessages,
		hasGitActionSection: () => plugin.hasGitActionSection(),
		currentWorkspaceRoot: () => plugin.currentWorkspaceRoot(),
		selectedItem: () => plugin.selectedItem(),
		selectedStagedFilePath: () => plugin.selectedStagedFilePath(),
		selectGitAction: (id) => plugin.selectGitAction(id),
		scheduleRefresh: () => plugin.scheduleRefresh(),
		log: (msg) => plugin.log(msg),
		describePath: (p) => plugin.describePath(p),
	};
}

export function getWorkspaceState(plugin: any): WorkspaceHandlerState {
	return {
		selectedItem: () => plugin.selectedItem(),
		get workspaceNotice() { return plugin.workspaceNotice ?? ''; },
		set workspaceNotice(val) { plugin.workspaceNotice = val; },
		get renderedPrefixLineCount() { return plugin.renderedPrefixLineCount; },
		set renderedPrefixLineCount(val) { plugin.renderedPrefixLineCount = val; },
		get suppressNextSelectEvent() { return plugin.suppressNextSelectEvent; },
		set suppressNextSelectEvent(val) { plugin.suppressNextSelectEvent = val; },
		scheduleRefresh: () => plugin.scheduleRefresh(),
		get externalEntries() { return plugin.externalEntries; },
		set externalEntries(val) { plugin.externalEntries = val; },
		get expanded() { return plugin.expanded; },
		set expanded(val) { plugin.expanded = val; },
		get roots() { return plugin.roots; },
		set roots(val) { plugin.roots = val; },
		get selected() { return plugin.selected; },
		set selected(val) { plugin.selected = val; },
		get workspaceSnapshot() { return plugin.workspaceSnapshot; },
		set workspaceSnapshot(val) { plugin.workspaceSnapshot = val; },
		log: (msg) => plugin.log(msg),
		buildOpenFileCommand: (p, f, a) => plugin.buildOpenFileCommand(p, f, a),
		exitExternalPickerMode: (c) => plugin.exitExternalPickerMode(c),
	};
}

export function getWorkspaceActionsState(plugin: any): WorkspaceActionsState {
	return {
		get workspaceMode() { return plugin.workspaceMode; },
		set workspaceMode(val) { plugin.workspaceMode = val; },
		get workspaceSaveName() { return plugin.workspaceSaveName; },
		set workspaceSaveName(val) { plugin.workspaceSaveName = val; },
		get workspaceSnapshot() { return plugin.workspaceSnapshot; },
		set workspaceSnapshot(val) { plugin.workspaceSnapshot = val; },
		get workspaceNotice() { return plugin.workspaceNotice; },
		set workspaceNotice(val) { plugin.workspaceNotice = val; },
		get externalPickerMode() { return plugin.externalPickerMode; },
		set externalPickerMode(val) { plugin.externalPickerMode = val; },
		get roots() { return plugin.roots; },
		set roots(val) { plugin.roots = val; },
		get expanded() { return plugin.expanded; },
		set expanded(val) { plugin.expanded = val; },
		get selected() { return plugin.selected; },
		set selected(val) { plugin.selected = val; },
		get externalEntries() { return plugin.externalEntries; },
		set externalEntries(val) { plugin.externalEntries = val; },
		get createMode() { return plugin.createMode; },
		set createMode(val) { plugin.createMode = val; },
		get createName() { return plugin.createName; },
		set createName(val) { plugin.createName = val; },
		get openPending() { return plugin.openPending; },
		set openPending(val) { plugin.openPending = val; },
		get prefixPending() { return plugin.prefixPending; },
		set prefixPending(val) { plugin.prefixPending = val; },
		get deletePending() { return plugin.deletePending; },
		set deletePending(val) { plugin.deletePending = val; },
		get restorePending() { return plugin.restorePending; },
		set restorePending(val) { plugin.restorePending = val; },
		get renderedPrefixLineCount() { return plugin.renderedPrefixLineCount; },
		set renderedPrefixLineCount(val) { plugin.renderedPrefixLineCount = val; },
		get suppressNextSelectEvent() { return plugin.suppressNextSelectEvent; },
		set suppressNextSelectEvent(val) { plugin.suppressNextSelectEvent = val; },
		scheduleRefresh: () => plugin.scheduleRefresh(),
		log: (msg) => plugin.log(msg),
		describePath: (p) => plugin.describePath(p),
		selectedItem: () => plugin.selectedItem(),
		currentWorkspaceRoot: () => plugin.currentWorkspaceRoot(),
		service: plugin.service,
		getWorkspaceState: () => getWorkspaceState(plugin),
	};
}

export function getItemOpsState(plugin: any): ItemOpsState {
	return {
		get createMode() { return plugin.createMode; },
		set createMode(val) { plugin.createMode = val; },
		get createName() { return plugin.createName; },
		set createName(val) { plugin.createName = val; },
		get roots() { return plugin.roots; },
		set roots(val) { plugin.roots = val; },
		get expanded() { return plugin.expanded; },
		set expanded(val) { plugin.expanded = val; },
		get deletedStack() { return plugin.deletedStack; },
		set deletedStack(val) { plugin.deletedStack = val; },
		get workspaceNotice() { return plugin.workspaceNotice; },
		set workspaceNotice(val) { plugin.workspaceNotice = val; },
		get renderedPrefixLineCount() { return plugin.renderedPrefixLineCount; },
		set renderedPrefixLineCount(val) { plugin.renderedPrefixLineCount = val; },
		get suppressNextSelectEvent() { return plugin.suppressNextSelectEvent; },
		set suppressNextSelectEvent(val) { plugin.suppressNextSelectEvent = val; },
		selectedItem: () => plugin.selectedItem(),
		service: plugin.service,
		scheduleRefresh: () => plugin.scheduleRefresh(),
		log: (msg) => plugin.log(msg),
		describePath: (p) => plugin.describePath(p),
	};
}

export function getSelectionState(plugin: any): SelectionState {
	return {
		get selected() { return plugin.selected; },
		set selected(val) { plugin.selected = val; },
		get items() { return plugin.items; },
		set items(val) { plugin.items = val; },
		get expanded() { return plugin.expanded; },
		set expanded(val) { plugin.expanded = val; },
		get roots() { return plugin.roots; },
		set roots(val) { plugin.roots = val; },
		get suppressNextSelectEvent() { return plugin.suppressNextSelectEvent; },
		set suppressNextSelectEvent(val) { plugin.suppressNextSelectEvent = val; },
		get stagedFilesExpanded() { return plugin.stagedFilesExpanded; },
		set stagedFilesExpanded(val) { plugin.stagedFilesExpanded = val; },
		get directoryTransitionInFlight() { return plugin.directoryTransitionInFlight; },
		set directoryTransitionInFlight(val) { plugin.directoryTransitionInFlight = val; },
		currentSelectableCount: () => plugin.currentSelectableCount(),
		selectedItem: () => plugin.selectedItem(),
		selectedGitAction: () => plugin.selectedGitAction(),
		selectedStagedFilePath: () => plugin.selectedStagedFilePath(),
		selectedFileAction: () => plugin.selectedFileAction(),
		executeFileAction: (actionId: any) => plugin.executeFileAction(actionId),
		getGitState: () => getGitState(plugin),
		scheduleRefresh: () => plugin.scheduleRefresh(),
		buildOpenFileCommand: (filePath: string, focus: boolean, addToOpenEditors: boolean) => plugin.buildOpenFileCommand(filePath, focus, addToOpenEditors),
		log: (msg: string) => plugin.log(msg),
		describePath: (p: string) => plugin.describePath(p),
	};
}

export function getPickerKeyState(plugin: any): PickerKeyHandlerState {
	return {
		exitWorkspaceMode: (c) => plugin.exitWorkspaceMode(c),
		exitExternalPickerMode: (c) => plugin.exitExternalPickerMode(c),
		commitWorkspaceSave: () => plugin.commitWorkspaceSave(),
		get workspaceSaveName() { return plugin.workspaceSaveName; },
		set workspaceSaveName(val) { plugin.workspaceSaveName = val; },
		moveSelectionWithoutPreview: (d) => plugin.moveSelectionWithoutPreview(d),
		navigateLeftLocally: () => plugin.navigateLeftLocally(),
		toggleSelectedDirectoryLocally: () => plugin.toggleSelectedDirectoryLocally(),
		rebaseIntoSelectedDirectoryLocally: () => plugin.rebaseIntoSelectedDirectoryLocally(),
		handleWorkspaceOpenSecondaryAction: () => plugin.handleWorkspaceOpenSecondaryAction(),
		handleWorkspaceOpenPrimaryAction: () => plugin.handleWorkspaceOpenPrimaryAction(),
		handleExternalFileSecondaryAction: () => plugin.handleExternalFileSecondaryAction(),
		handleExternalFilePrimaryAction: () => plugin.handleExternalFilePrimaryAction(),
		confirmExternalFolderSelection: () => confirmExternalFolderSelection(getWorkspaceState(plugin)),
		get openPending() { return plugin.openPending; },
		set openPending(val) { plugin.openPending = val; },
	};
}
