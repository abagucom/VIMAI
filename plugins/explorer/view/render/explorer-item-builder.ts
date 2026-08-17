import { WORKSPACE_SHORTCUT_EXTENSION } from '../../../../src/core/system/ui-infra/keybindings/workspace-shortcut.js';
import type { ExplorerEntry } from '../../core/explorer.types.js';

export interface ItemBuilderState {
	workspaceMode: any;
	externalPickerMode: any;
	externalEntries: any[];
	expanded: Set<string>;
	roots: string[];
	service: any;
	workspaceItemCount: number;
	items: ExplorerEntry[];
	selected: number;
	currentSelectableCount: () => number;
	shouldRenderExternalEntries: () => boolean;
	refreshGitActionState: () => Promise<void>;
}

export function filterItemsForMode(state: ItemBuilderState, items: ExplorerEntry[]): ExplorerEntry[] {
	if (state.workspaceMode === 'save') {
		return items.filter((item) => item.isDir);
	}
	if (state.workspaceMode === 'open') {
		return items.filter((item) => item.isDir || item.path.endsWith(WORKSPACE_SHORTCUT_EXTENSION));
	}
	if (state.externalPickerMode === 'folder') {
		return items.filter((item) => item.isDir);
	}
	return items;
}

export async function buildExternalItems(state: ItemBuilderState): Promise<ExplorerEntry[]> {
	const items: ExplorerEntry[] = [];
	for (let index = 0; index < state.externalEntries.length; index++) {
		const entry = state.externalEntries[index];
		const rootItem: ExplorerEntry = {
			path: entry.path,
			isDir: entry.isDir,
			depth: 0,
			rootIndex: index,
			scope: 'external',
			externalRootPath: entry.isDir ? entry.path : undefined,
		};
		items.push(rootItem);

		if (!entry.isDir || !state.expanded.has(entry.path)) {
			continue;
		}

		const childItems = await state.service.scanDirectoryContents(entry.path, 1, index, state.expanded);
		items.push(
			...childItems.map((item: any) => ({
				...item,
				scope: 'external' as const,
				externalRootPath: entry.path,
			})),
		);
	}
	return items;
}

export async function refreshItems(state: ItemBuilderState, explicitRoots?: string[]): Promise<void> {
	const targetRoots = explicitRoots ?? state.roots;
	const scannedItems = filterItemsForMode(state, await state.service.scanRoots(targetRoots, state.expanded));
	const externalItems = state.shouldRenderExternalEntries() ? await buildExternalItems(state) : [];
	const gitStatusRoots = [...targetRoots, ...state.externalEntries.map((entry) => entry.path)];

	state.workspaceItemCount = scannedItems.length;
	state.items = await state.service.decorateGitStatuses([...scannedItems, ...externalItems], gitStatusRoots);
	state.selected = Math.min(state.selected, Math.max(0, state.currentSelectableCount() - 1));
	await state.refreshGitActionState();
}
