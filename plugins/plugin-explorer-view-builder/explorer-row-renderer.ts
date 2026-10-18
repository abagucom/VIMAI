import {
	EXPLORER_GIT_ACTION_MESSAGE_INDENT,
	EXPLORER_GIT_ACTION_MESSAGE_PREFIX,
	EXPLORER_GIT_STAGED_FILE_INDENT,
	EXPLORER_GIT_STAGED_FILE_SELECTED_MARKER,
	EXPLORER_GIT_STAGED_FILE_UNSELECTED_MARKER,
	EXPLORER_GIT_STAGED_FILES_EMPTY_LABEL,
	EXPLORER_HEADER_DIVIDER_CHARACTER,
	EXPLORER_SELECTED_MARKER,
	EXPLORER_UNSELECTED_MARKER,
	EXTERNAL_SECTION_LABEL,
	RED_TAG_CLOSE,
	RED_TAG_OPEN,
	WRAP_BREAK_CHARACTERS,
} from '../plugin-explorer/explorer.constants.js';

import type { ExplorerGitAction } from '../plugin-explorer-git/explorer.git-actions.js';
import type { ExplorerContentRow, ExplorerEntry, ExplorerFileAction } from '../plugin-explorer/explorer.types.js';
import { ExplorerViewBuilder } from './view-builder.js';

export function buildExplorerHeaderDivider(width: number): string {
	return EXPLORER_HEADER_DIVIDER_CHARACTER.repeat(Math.max(1, width));
}

export function findWrapIndex(line: string, width: number): number {
	let wrapIndex = width;
	for (const breakCharacter of WRAP_BREAK_CHARACTERS) {
		const characterIndex = line.lastIndexOf(breakCharacter, width - 1);
		if (characterIndex < 0) continue;
		const candidateIndex = breakCharacter === ' ' ? characterIndex : characterIndex + 1;
		if (candidateIndex > Math.floor(width / 2)) {
			wrapIndex = Math.max(wrapIndex === width ? 0 : wrapIndex, candidateIndex);
		}
	}
	return wrapIndex > 0 ? wrapIndex : width;
}

export function wrapPrefixLine(line: string, innerWidth: number): string[] {
	const width = Math.max(1, innerWidth);
	if (line.length <= width || line === buildExplorerHeaderDivider(innerWidth)) {
		return [line];
	}

	const wrappedLines: string[] = [];
	let remaining = line;

	while (remaining.length > width) {
		const wrapIndex = findWrapIndex(remaining, width);
		wrappedLines.push(remaining.slice(0, wrapIndex).trimEnd());
		remaining = remaining.slice(wrapIndex).trimStart();
	}

	if (remaining) wrappedLines.push(remaining);
	return wrappedLines.length > 0 ? wrappedLines : [''];
}

export function buildStagedFileLine(filePath: string, isFocused: boolean, selectedStagedFiles: Set<string>): string {
	const marker = isFocused ? EXPLORER_SELECTED_MARKER : EXPLORER_UNSELECTED_MARKER;
	const selectionMarker = selectedStagedFiles.has(filePath)
		? EXPLORER_GIT_STAGED_FILE_SELECTED_MARKER
		: EXPLORER_GIT_STAGED_FILE_UNSELECTED_MARKER;
	return `${marker} ${EXPLORER_GIT_STAGED_FILE_INDENT}${RED_TAG_OPEN}-${RED_TAG_CLOSE} ${selectionMarker} ${filePath}`;
}

export function buildGitActionMessageRows(message: string, innerWidth: number): ExplorerContentRow[] {
	const wrappedMessageLines = wrapPrefixLine(
		`${EXPLORER_GIT_ACTION_MESSAGE_PREFIX}${message}`,
		Math.max(1, innerWidth - EXPLORER_GIT_ACTION_MESSAGE_INDENT.length),
	);

	return wrappedMessageLines.map((line) => ({
		line: `${EXPLORER_GIT_ACTION_MESSAGE_INDENT}${line}`,
		selectableIndex: null,
	}));
}

export function buildGitActionRows(
	gitActions: readonly ExplorerGitAction[],
	selected: number,
	stagedFilesExpanded: boolean,
	stagedFiles: string[],
	selectedStagedFiles: Set<string>,
	gitActionMessages: Record<string, string>,
	renderGitActionLabelFn: (action: ExplorerGitAction) => string,
	innerWidth: number,
	startSelectableIndex: number,
): ExplorerContentRow[] {
	const rows: ExplorerContentRow[] = [];
	let selectableIndex = startSelectableIndex;

	for (const action of gitActions) {
		const actionSelectableIndex = selectableIndex;
		rows.push({
			line: ExplorerViewBuilder.renderActionLines([renderGitActionLabelFn(action)], actionSelectableIndex === selected ? 0 : -1)[0],
			selectableIndex: actionSelectableIndex,
		});
		selectableIndex += 1;

		if (action.id === 'staged-files' && stagedFilesExpanded) {
			if (stagedFiles.length === 0) {
				rows.push({
					line: `${EXPLORER_UNSELECTED_MARKER} ${EXPLORER_GIT_STAGED_FILE_INDENT}${EXPLORER_GIT_STAGED_FILES_EMPTY_LABEL}`,
					selectableIndex: null,
				});
			}

			for (const filePath of stagedFiles) {
				rows.push({
					line: buildStagedFileLine(filePath, selectableIndex === selected, selectedStagedFiles),
					selectableIndex,
				});
				selectableIndex += 1;
			}
		}

		const actionMessage = gitActionMessages[action.id];
		if (actionMessage && actionSelectableIndex === selected) {
			rows.push(...buildGitActionMessageRows(actionMessage, innerWidth));
		}
	}

	return rows;
}

export function buildContentRows(
	items: ExplorerEntry[],
	workspaceItemCount: number,
	selectedItem: ExplorerEntry | null,
	selected: number,
	expanded: Set<string>,
	shouldRenderExternalEntries: () => boolean,
	hasGitActionSection: () => boolean,
	gitActions: readonly ExplorerGitAction[],
	stagedFilesExpanded: boolean,
	stagedFiles: string[],
	selectedStagedFiles: Set<string>,
	gitActionMessages: Record<string, string>,
	renderGitActionLabelFn: (action: ExplorerGitAction) => string,
	innerWidth: number,
	hasFileActionSection?: () => boolean,
	fileActions?: readonly ExplorerFileAction[],
): ExplorerContentRow[] {
	const rows: ExplorerContentRow[] = [];
	const workspaceItems = items.slice(0, workspaceItemCount);
	const externalItems = items.slice(workspaceItemCount);
	const workspaceSelectedIndex = selectedItem?.scope !== 'external' && selected >= 0 && selected < workspaceItemCount
		? selected
		: -1;
	const externalSelectedIndex = selectedItem?.scope === 'external'
		? selected - workspaceItemCount
		: -1;

	for (const line of ExplorerViewBuilder.renderLines(workspaceItems, workspaceSelectedIndex, expanded)) {
		rows.push({ line, selectableIndex: rows.filter((row) => row.selectableIndex !== null).length });
	}

	if (externalItems.length > 0 && shouldRenderExternalEntries()) {
		rows.push({ line: EXTERNAL_SECTION_LABEL, selectableIndex: null });
		for (const line of ExplorerViewBuilder.renderLines(externalItems, externalSelectedIndex, expanded)) {
			rows.push({ line, selectableIndex: rows.filter((row) => row.selectableIndex !== null).length });
		}
	}

	if (hasGitActionSection()) {
		rows.push({ line: buildExplorerHeaderDivider(innerWidth), selectableIndex: null });
		rows.push(...buildGitActionRows(gitActions, selected, stagedFilesExpanded, stagedFiles, selectedStagedFiles, gitActionMessages, renderGitActionLabelFn, innerWidth, rows.filter((row) => row.selectableIndex !== null).length));
	}

	if (hasFileActionSection?.() && fileActions && fileActions.length > 0) {
		rows.push({ line: buildExplorerHeaderDivider(innerWidth), selectableIndex: null });
		for (const action of fileActions) {
			const actionSelectableIndex = rows.filter((row) => row.selectableIndex !== null).length;
			rows.push({
				line: ExplorerViewBuilder.renderActionLines([action.label], actionSelectableIndex === selected ? 0 : -1)[0],
				selectableIndex: actionSelectableIndex,
			});
		}
	}

	return rows;
}
