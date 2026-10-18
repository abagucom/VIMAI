import { Rect } from '../../src/system-layout/layout.js';
import { SidebarCommand } from '../../src/plugins-tool-read/plugins.js';
import * as constants from '../plugin-explorer/explorer.constants.js';
import { ExplorerGitAction } from '../plugin-explorer-git/explorer.git-actions.js';
import { renderGitActionLabel } from '../plugin-explorer-git/explorer-git-handler.js';
import { buildPrefixLines } from '../plugin-explorer-view-builder/explorer-rendering-helper.js';
import { buildContentRows } from '../plugin-explorer-view-builder/explorer-row-renderer.js';
import { ExplorerContentRow } from '../plugin-explorer/explorer.types.js';

export function renderLines(plugin: any, innerWidth: number): string[] {
	const prefixLines = buildPrefixLines(plugin, innerWidth);
	plugin.renderedPrefixLineCount = prefixLines.length;
	plugin.lastRenderedInnerWidth = innerWidth;
	plugin.lastRenderedContentRows = buildContentRows(
		plugin.items,
		plugin.workspaceItemCount,
		plugin.selectedItem(),
		plugin.selected,
		plugin.expanded,
		() => plugin.shouldRenderExternalEntries(),
		() => plugin.hasGitActionSection(),
		plugin.currentGitActions(),
		plugin.stagedFilesExpanded,
		plugin.stagedFiles,
		plugin.selectedStagedFiles,
		plugin.gitActionMessages,
		(action: ExplorerGitAction) => renderGitActionLabel(action, plugin.stagedFilesExpanded),
		innerWidth,
		() => plugin.hasFileActionSection?.() ?? false,
		plugin.currentFileActions?.() ?? [],
	);
	return [...prefixLines, ...plugin.lastRenderedContentRows.map((row: any) => row.line)];
}

export function selectedIndex(plugin: any): number | null {
	if (plugin.selected < 0 || plugin.selected >= plugin.currentSelectableCount()) return null;
	const rowIndex = currentContentRows(plugin).findIndex((row) => row.selectableIndex === plugin.selected);
	return rowIndex < 0 ? null : nonItemPrefixLineCount(plugin) + rowIndex;
}

export function currentContentRows(plugin: any): ExplorerContentRow[] {
	return plugin.lastRenderedContentRows.length > 0
		? plugin.lastRenderedContentRows
		: buildContentRows(
			plugin.items,
			plugin.workspaceItemCount,
			plugin.selectedItem(),
			plugin.selected,
			plugin.expanded,
			() => plugin.shouldRenderExternalEntries(),
			() => plugin.hasGitActionSection(),
			plugin.currentGitActions(),
			plugin.stagedFilesExpanded,
			plugin.stagedFiles,
			plugin.selectedStagedFiles,
			plugin.gitActionMessages,
			(action: ExplorerGitAction) => renderGitActionLabel(action, plugin.stagedFilesExpanded),
			plugin.lastRenderedInnerWidth,
			() => plugin.hasFileActionSection?.() ?? false,
			plugin.currentFileActions?.() ?? [],
		);
}

export function nonItemPrefixLineCount(plugin: any): number {
	if (plugin.renderedPrefixLineCount > 0) return plugin.renderedPrefixLineCount;
	const workspaceNoticeLineCount = plugin.workspaceNotice ? 1 : 0;
	if (plugin.workspaceMode === 'save' || plugin.externalPickerMode) return workspaceNoticeLineCount + 3;
	if (plugin.workspaceMode === 'open' || plugin.createMode || plugin.openPending || plugin.prefixPending || plugin.deletePending || plugin.restorePending) {
		return workspaceNoticeLineCount + 1;
	}
	return workspaceNoticeLineCount + 2;
}

export function shouldIgnoreSelectEvent(plugin: any, index: number): boolean {
	if (!plugin.suppressNextSelectEvent) return false;
	const expectedIndex = selectedIndex(plugin);
	if (expectedIndex === null) return true;
	return index === expectedIndex;
}

export function previewSelectedItem(plugin: any): SidebarCommand[] {
	if (plugin.selectedGitAction() || plugin.selectedStagedFilePath() || plugin.selectedFileAction?.()) return [];
	const item = plugin.selectedItem();
	if (!item) return [];
	if (item.isDir) {
		plugin.log(`${plugin.describePath(item.path)} ${constants.EXPLORER_SELECTABLE_LOG_SUFFIX}`);
		return [];
	}
	return plugin.buildOpenFileCommand(item.path, constants.PREVIEW_FILE_FOCUS, constants.PREVIEW_FILE_ADD_TO_OPEN_EDITORS);
}

export async function handleSelect(plugin: any, index: number): Promise<SidebarCommand[]> {
	if (shouldIgnoreSelectEvent(plugin, index)) {
		plugin.suppressNextSelectEvent = false;
		return [];
	}

	const rowIndex = index - nonItemPrefixLineCount(plugin);
	const row = rowIndex >= 0 ? currentContentRows(plugin)[rowIndex] : null;
	const itemIndex = row?.selectableIndex ?? -1;

	if (itemIndex < 0 || itemIndex >= plugin.currentSelectableCount()) {
		return [];
	}

	plugin.selected = itemIndex;

	if (plugin.workspaceMode || plugin.externalPickerMode) {
		return [];
	}

	const fileAction = plugin.selectedFileAction?.();
	if (fileAction && typeof plugin.executeFileAction === 'function') {
		return plugin.executeFileAction(fileAction.id);
	}

	return previewSelectedItem(plugin);
}

export function render(plugin: any, bounds: Rect): string[] {
	return renderLines(plugin, Math.max(1, bounds.width - 2));
}
