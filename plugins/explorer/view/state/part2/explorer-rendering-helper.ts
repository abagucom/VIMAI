import {
	EXPLORER_DELETE_PENDING_PROMPT,
	EXPLORER_OPEN_ACTION_PROMPT,
	EXPLORER_RESTORE_PENDING_PROMPT,
	EXTERNAL_DIR_PROMPT,
	EXTERNAL_FILE_PROMPT,
	EXTERNAL_LOCATION_PREFIX,
	WORKSPACE_OPEN_PROMPT,
	WORKSPACE_SAVE_LOCATION_PREFIX,
	WORKSPACE_SAVE_PROMPT,
} from '../../../core/explorer.constants.js';
import { buildExplorerHeaderDivider, wrapPrefixLine } from '../../render/explorer-row-renderer.js';

export function buildPrefixLines(plugin: any, innerWidth: number): string[] {
	const prefixLines: string[] = [];
	if (plugin.workspaceNotice) {
		prefixLines.push(...wrapPrefixLine(plugin.workspaceNotice, innerWidth));
	}

	if (plugin.workspaceMode === 'save') {
		prefixLines.push(...wrapPrefixLine(`${WORKSPACE_SAVE_PROMPT} ${plugin.workspaceSaveName}_`, innerWidth));
		prefixLines.push(...wrapPrefixLine(`${WORKSPACE_SAVE_LOCATION_PREFIX} ${plugin.currentWorkspaceRoot()}`, innerWidth));
		prefixLines.push(buildExplorerHeaderDivider(innerWidth));
		return prefixLines;
	}

	if (plugin.externalPickerMode === 'file') {
		prefixLines.push(...wrapPrefixLine(EXTERNAL_FILE_PROMPT, innerWidth));
		prefixLines.push(...wrapPrefixLine(`${EXTERNAL_LOCATION_PREFIX} ${plugin.currentWorkspaceRoot()}`, innerWidth));
		prefixLines.push(buildExplorerHeaderDivider(innerWidth));
		return prefixLines;
	}

	if (plugin.externalPickerMode === 'folder') {
		prefixLines.push(...wrapPrefixLine(EXTERNAL_DIR_PROMPT, innerWidth));
		prefixLines.push(...wrapPrefixLine(`${EXTERNAL_LOCATION_PREFIX} ${plugin.currentWorkspaceRoot()}`, innerWidth));
		prefixLines.push(buildExplorerHeaderDivider(innerWidth));
		return prefixLines;
	}

	if (plugin.workspaceMode === 'open') {
		prefixLines.push(...wrapPrefixLine(WORKSPACE_OPEN_PROMPT, innerWidth));
		return prefixLines;
	}

	if (plugin.createMode) {
		prefixLines.push(...wrapPrefixLine(`new ${plugin.createMode}> ${plugin.createName}_`, innerWidth));
		return prefixLines;
	}

	if (plugin.openPending) {
		prefixLines.push(...wrapPrefixLine(EXPLORER_OPEN_ACTION_PROMPT, innerWidth));
		return prefixLines;
	}

	if (plugin.prefixPending) {
		prefixLines.push(...wrapPrefixLine('new> d:directory | f:file | Esc:cancel', innerWidth));
		return prefixLines;
	}

	if (plugin.deletePending) {
		prefixLines.push(...wrapPrefixLine(EXPLORER_DELETE_PENDING_PROMPT, innerWidth));
		return prefixLines;
	}

	if (plugin.restorePending) {
		prefixLines.push(...wrapPrefixLine(EXPLORER_RESTORE_PENDING_PROMPT, innerWidth));
		return prefixLines;
	}

	prefixLines.push(...wrapPrefixLine(plugin.currentWorkspaceRoot(), innerWidth));
	prefixLines.push(buildExplorerHeaderDivider(innerWidth));
	return prefixLines;
}
