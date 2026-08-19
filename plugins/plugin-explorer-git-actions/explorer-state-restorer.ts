import type { ExplorerExternalEntry, ExplorerState } from '../plugin-explorer/explorer.types.js';

export function restoreExplorerPluginState(plugin: any, cwd: string, state: any): void {
	plugin.workspaceMode = null;
	plugin.workspaceSnapshot = null;
	plugin.workspaceSaveName = '';
	plugin.workspaceNotice = '';
	plugin.renderedPrefixLineCount = 0;
	plugin.createMode = null;
	plugin.createName = '';
	plugin.openPending = false;
	plugin.prefixPending = false;
	plugin.deletePending = false;
	plugin.restorePending = false;
	plugin.externalPickerMode = null;
	plugin.suppressNextSelectEvent = false;
	if (state) {
		plugin.expanded = new Set(state.expanded || []);
		plugin.roots = state.roots || [cwd];
		plugin.selected = state.selected || 0;
		plugin.externalEntries = Array.isArray(state.externalEntries)
			? state.externalEntries.filter((entry: ExplorerExternalEntry | null | undefined): entry is ExplorerExternalEntry => Boolean(entry?.path && typeof entry.isDir === 'boolean'))
			: [];
	} else {
		plugin.roots = [cwd];
		plugin.externalEntries = [];
	}
}

export function persistExplorerPluginState(plugin: any): ExplorerState {
	return {
		expanded: Array.from(plugin.expanded),
		roots: plugin.roots,
		selected: plugin.selected,
		externalEntries: plugin.externalEntries,
	};
}
