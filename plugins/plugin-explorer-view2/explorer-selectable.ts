import { EXPLORER_GIT_ACTIONS, ExplorerGitAction } from '../plugin-explorer-git/explorer.git-actions.js';
import type { ExplorerEntry, ExplorerSelectableEntry } from '../plugin-explorer/explorer.types.js';

export function currentGitActions(plugin: any): readonly ExplorerGitAction[] {
	return plugin.workspaceMode || plugin.externalPickerMode || plugin.createMode || plugin.openPending || plugin.prefixPending || plugin.deletePending || plugin.restorePending
		? []
		: EXPLORER_GIT_ACTIONS;
}

export function currentSelectableEntries(plugin: any): ExplorerSelectableEntry[] {
	const entries: ExplorerSelectableEntry[] = plugin.items.map((_: any, itemIndex: number) => ({ kind: 'item', itemIndex }));
	for (const action of currentGitActions(plugin)) {
		entries.push({ kind: 'action', actionId: action.id });
		if (action.id !== 'staged-files' || !plugin.stagedFilesExpanded) continue;
		entries.push(...plugin.stagedFiles.map((filePath: string) => ({ kind: 'staged-file' as const, filePath })));
	}
	return entries;
}

export function currentSelectableCount(plugin: any): number {
	return currentSelectableEntries(plugin).length;
}

export function currentSelectableEntry(plugin: any): ExplorerSelectableEntry | null {
	const entries = currentSelectableEntries(plugin);
	return plugin.selected >= 0 && plugin.selected < entries.length ? entries[plugin.selected] ?? null : null;
}

export function selectedItem(plugin: any): ExplorerEntry | null {
	const entry = currentSelectableEntry(plugin);
	return entry?.kind === 'item' ? plugin.items[entry.itemIndex] ?? null : null;
}

export function selectedGitAction(plugin: any): ExplorerGitAction | null {
	const entry = currentSelectableEntry(plugin);
	return entry?.kind === 'action'
		? currentGitActions(plugin).find((action) => action.id === entry.actionId) ?? null
		: null;
}

export function selectedStagedFilePath(plugin: any): string | null {
	const entry = currentSelectableEntry(plugin);
	return entry?.kind === 'staged-file' ? entry.filePath : null;
}
