import type { Config } from '../../src/app/app-entry/config.js';
import type { SidebarCommand } from '../../src/plugins-tool-read/plugins.js';
import {
	EXPLORER_GIT_COMMIT_STAGED_LOG_PREFIX,
	EXPLORER_GIT_REPOSITORY_ERROR,
	EXPLORER_GIT_REVERT_ALL_UNSTAGED_LOG_PREFIX,
	EXPLORER_GIT_REVERT_ALL_UNSTAGED_SUCCESS,
	EXPLORER_GIT_STAGE_ALL_AND_COMMIT_LOG_PREFIX,
	EXPLORER_GIT_STAGE_ALL_LOG_PREFIX,
	EXPLORER_GIT_STAGE_ALL_SUCCESS,
	EXPLORER_GIT_STAGE_ALL_TRACKED_AND_COMMIT_LOG_PREFIX,
	EXPLORER_GIT_STAGE_ALL_TRACKED_LOG_PREFIX,
	EXPLORER_GIT_STAGE_ALL_TRACKED_SUCCESS,
	EXPLORER_GIT_STAGED_FILES_COLLAPSED_PREFIX,
	EXPLORER_GIT_STAGED_FILES_EXPANDED_PREFIX,
	EXPLORER_GIT_UNSTAGE_ALL_LOG_PREFIX,
	EXPLORER_GIT_UNSTAGE_ALL_SUCCESS,
	EXPLORER_GIT_UNSTAGE_SELECTED_LOG_PREFIX,
	EXPLORER_GIT_UNSTAGE_SELECTED_SUCCESS,
} from '../plugin-explorer/explorer.constants.js';
import type { ExplorerGitAction, ExplorerGitActionId, ExplorerGitActionRunner } from './explorer.git-actions.js';
import type { ExplorerService } from '../plugin-explorer/explorer.service.js';

export interface GitHandlerState {
	gitActionRunner: ExplorerGitActionRunner;
	service: ExplorerService;
	selectedStagedFiles: Set<string>;
	stagedFiles: string[];
	stagedFilesExpanded: boolean;
	gitActionMessages: Record<string, string>;
	hasGitActionSection: () => boolean;
	currentWorkspaceRoot: () => string;
	selectedItem: () => any;
	selectedStagedFilePath: () => string | null;
	selectGitAction: (id: ExplorerGitActionId) => void;
	scheduleRefresh: () => Promise<void>;
	log: (msg: string) => void;
	describePath: (path: string) => string;
}

export function renderGitActionLabel(action: ExplorerGitAction, stagedFilesExpanded = false): string {
	if (action.id !== 'staged-files') {
		return action.label;
	}
	const prefix = stagedFilesExpanded
		? EXPLORER_GIT_STAGED_FILES_EXPANDED_PREFIX
		: EXPLORER_GIT_STAGED_FILES_COLLAPSED_PREFIX;
	return `${prefix}${action.label}`;
}

export function toggleStagedFileSelection(state: GitHandlerState, filePath: string): void {
	if (state.selectedStagedFiles.has(filePath)) {
		state.selectedStagedFiles.delete(filePath);
	} else {
		state.selectedStagedFiles.add(filePath);
	}
}

export async function refreshGitActionState(state: GitHandlerState): Promise<void> {
	if (!state.hasGitActionSection()) {
		state.stagedFiles = [];
		state.stagedFilesExpanded = false;
		state.selectedStagedFiles.clear();
		return;
	}
	const repoRoot = await state.service.resolveGitRepoRoot(state.currentWorkspaceRoot());
	if (!repoRoot) {
		state.stagedFiles = [];
		state.stagedFilesExpanded = false;
		state.selectedStagedFiles.clear();
		return;
	}
	state.stagedFiles = await state.gitActionRunner.getStagedFiles(repoRoot);
	if (state.stagedFiles.length === 0) {
		state.stagedFilesExpanded = false;
	}
	state.selectedStagedFiles = new Set(
		[...state.selectedStagedFiles].filter((filePath) => state.stagedFiles.includes(filePath)),
	);
}

export async function unstageSelectedStagedFiles(state: GitHandlerState): Promise<SidebarCommand[]> {
	const repoRoot = await state.service.resolveGitRepoRoot(state.currentWorkspaceRoot());
	if (!repoRoot) {
		state.gitActionMessages['staged-files'] = EXPLORER_GIT_REPOSITORY_ERROR;
		state.selectGitAction('staged-files');
		await state.scheduleRefresh();
		return [];
	}

	const selectedFilePath = state.selectedStagedFilePath();
	const filePaths = state.selectedStagedFiles.size > 0
		? [...state.selectedStagedFiles]
		: selectedFilePath ? [selectedFilePath] : [];

	if (filePaths.length === 0) {
		state.selectGitAction('staged-files');
		await state.scheduleRefresh();
		return [];
	}

	try {
		await state.gitActionRunner.unstageFiles(repoRoot, filePaths);
		state.selectedStagedFiles.clear();
		state.gitActionMessages['staged-files'] = EXPLORER_GIT_UNSTAGE_SELECTED_SUCCESS;
		state.selectGitAction('staged-files');
		await state.scheduleRefresh();
		state.log(`${EXPLORER_GIT_UNSTAGE_SELECTED_LOG_PREFIX} ${state.describePath(repoRoot)}: ${filePaths.join(', ')}`);
	} catch (error) {
		state.gitActionMessages['staged-files'] = error instanceof Error ? error.message : String(error);
		state.selectGitAction('staged-files');
		await state.scheduleRefresh();
	}
	return [];
}

export async function executeGitAction(
	state: GitHandlerState,
	actionId: ExplorerGitActionId,
	config: Config,
): Promise<SidebarCommand[]> {
	const repoRoot = await state.service.resolveGitRepoRoot(state.currentWorkspaceRoot());
	if (!repoRoot) {
		state.gitActionMessages[actionId] = EXPLORER_GIT_REPOSITORY_ERROR;
		state.selectGitAction(actionId);
		await state.scheduleRefresh();
		return [];
	}

	delete state.gitActionMessages[actionId];
	try {
		switch (actionId) {
			case 'stage-all':
				await state.gitActionRunner.stageAll(repoRoot);
				state.gitActionMessages[actionId] = EXPLORER_GIT_STAGE_ALL_SUCCESS;
				await state.scheduleRefresh();
				state.log(`${EXPLORER_GIT_STAGE_ALL_LOG_PREFIX} ${state.describePath(repoRoot)}`);
				break;
			case 'stage-all-tracked':
				await state.gitActionRunner.stageAllTracked(repoRoot);
				state.gitActionMessages[actionId] = EXPLORER_GIT_STAGE_ALL_TRACKED_SUCCESS;
				await state.scheduleRefresh();
				state.log(`${EXPLORER_GIT_STAGE_ALL_TRACKED_LOG_PREFIX} ${state.describePath(repoRoot)}`);
				break;
			case 'stage-all-and-commit': {
				const commitMessage = await state.gitActionRunner.stageAllAndCommit(repoRoot, config);
				state.gitActionMessages[actionId] = commitMessage;
				await state.scheduleRefresh();
				state.log(`${EXPLORER_GIT_STAGE_ALL_AND_COMMIT_LOG_PREFIX} ${state.describePath(repoRoot)}: ${commitMessage}`);
				break;
			}
			case 'stage-all-tracked-and-commit': {
				const commitMessage = await state.gitActionRunner.stageAllTrackedAndCommit(repoRoot, config);
				state.gitActionMessages[actionId] = commitMessage;
				await state.scheduleRefresh();
				state.log(`${EXPLORER_GIT_STAGE_ALL_TRACKED_AND_COMMIT_LOG_PREFIX} ${state.describePath(repoRoot)}: ${commitMessage}`);
				break;
			}
			case 'commit-staged': {
				const commitMessage = await state.gitActionRunner.commitStaged(repoRoot, config);
				state.gitActionMessages[actionId] = commitMessage;
				await state.scheduleRefresh();
				state.log(`${EXPLORER_GIT_COMMIT_STAGED_LOG_PREFIX} ${state.describePath(repoRoot)}: ${commitMessage}`);
				break;
			}
			case 'unstage-all':
				await state.gitActionRunner.unstageAll(repoRoot);
				state.selectedStagedFiles.clear();
				state.gitActionMessages[actionId] = EXPLORER_GIT_UNSTAGE_ALL_SUCCESS;
				await state.scheduleRefresh();
				state.log(`${EXPLORER_GIT_UNSTAGE_ALL_LOG_PREFIX} ${state.describePath(repoRoot)}`);
				break;
			case 'revert-all-unstaged':
				await state.gitActionRunner.revertAllUnstaged(repoRoot);
				state.gitActionMessages[actionId] = EXPLORER_GIT_REVERT_ALL_UNSTAGED_SUCCESS;
				await state.scheduleRefresh();
				state.log(`${EXPLORER_GIT_REVERT_ALL_UNSTAGED_LOG_PREFIX} ${state.describePath(repoRoot)}`);
				break;
		}
	} catch (error) {
		state.gitActionMessages[actionId] = error instanceof Error ? error.message : String(error);
		await state.scheduleRefresh();
	}
	return [];
}
