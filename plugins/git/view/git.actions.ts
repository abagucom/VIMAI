import { pluginLog, SidebarCommand, SidebarCommandType } from '../../../src/core/plugins/plugin-mgr/loader/plugins.js';
import { GitService } from '../core/git.service.js';
import { GitItem, GitItemType, GitUndoMode } from '../core/git.types.js';

const GIT_FETCH_STATUS = 'Fetched changes';
const GIT_PULL_STATUS = 'Pulled changes';
const GIT_PUSH_STATUS = 'Pushed changes';
const GIT_STAGE_ALL_TRACKED_STATUS = 'Staged all tracked changes';
const GIT_UNSTAGE_ALL_STATUS = 'Unstaged all changes';
const GIT_UNDO_STATUS = 'Undid last commit';
const GIT_UNDO_AND_UNSTAGE_STATUS = 'Undid last commit and unstaged changes';
const GIT_UNDO_HARD_STATUS = 'Undid last commit and discarded changes';
const GIT_REVERT_STATUS = 'Discarded uncommitted changes';
const GIT_FETCH_AND_MERGE_STATUS = 'Fetched and merged origin/main or origin/master';

export class GitActions {
    static async handleItemSelect(
        item: GitItem,
        service: GitService,
        refresh: () => Promise<void>,
        executeAction: (action: string) => Promise<SidebarCommand[]>
    ): Promise<SidebarCommand[]> {
        if (!item) return [];

        switch (item.type) {
            case GitItemType.Action:
                return await executeAction(item.payload);
            case GitItemType.File:
                if (item.staged) {
                    await service.unstageFile(item.label);
                    pluginLog('git', `unstaged ${item.label}`);
                } else {
                    await service.stageFile(item.label);
                    pluginLog('git', `staged ${item.label}`);
                }
                await refresh();
                break;
            case GitItemType.Branch:
                await service.checkout(item.label);
                pluginLog('git', `checked out branch ${item.label}`);
                await refresh();
                break;
        }
        return [];
    }

    static async execute(
        action: string,
        service: GitService,
        refresh: () => Promise<void>
    ): Promise<SidebarCommand[]> {
        switch (action) {
            case 'refresh':
                await refresh();
                pluginLog('git', 'refreshed repository status');
                break;
            case 'fetch':
                await service.fetch();
                await refresh();
                return [{ type: SidebarCommandType.SetStatus, payload: GIT_FETCH_STATUS }];
            case 'stage_all':
                await service.stageAll();
                await refresh();
                break;
            case 'stage_all_tracked':
                await service.stageAllTracked();
                await refresh();
                return [{ type: SidebarCommandType.SetStatus, payload: GIT_STAGE_ALL_TRACKED_STATUS }];
            case 'unstage_all':
                await service.unstageAll();
                await refresh();
                return [{ type: SidebarCommandType.SetStatus, payload: GIT_UNSTAGE_ALL_STATUS }];
            case 'commit':
                return [{ type: SidebarCommandType.FocusTarget, payload: 'open_commit_prompt' }];
            case 'commit_all_modified':
                return [{ type: SidebarCommandType.FocusTarget, payload: 'open_commit_all_modified_prompt' }];
            case 'commit_all':
                return [{ type: SidebarCommandType.FocusTarget, payload: 'open_commit_all_prompt' }];
            case 'push':
                await service.push();
                return [{ type: SidebarCommandType.SetStatus, payload: GIT_PUSH_STATUS }];
            case 'pull':
                await service.pull();
                return [{ type: SidebarCommandType.SetStatus, payload: GIT_PULL_STATUS }];
            case 'undo_last_commit':
                await service.undoLastCommit(GitUndoMode.Soft);
                await refresh();
                return [{ type: SidebarCommandType.SetStatus, payload: GIT_UNDO_STATUS }];
            case 'undo_last_commit_unstage_all':
                await service.undoLastCommit(GitUndoMode.Mixed);
                await refresh();
                return [{ type: SidebarCommandType.SetStatus, payload: GIT_UNDO_AND_UNSTAGE_STATUS }];
            case 'undo_last_commit_hard':
                await service.undoLastCommit(GitUndoMode.Hard);
                await refresh();
                return [{ type: SidebarCommandType.SetStatus, payload: GIT_UNDO_HARD_STATUS }];
            case 'revert_to_last_commit':
                await service.discardUncommittedChanges();
                await refresh();
                return [{ type: SidebarCommandType.SetStatus, payload: GIT_REVERT_STATUS }];
            case 'fetch_and_merge_main_or_master':
                await service.fetchAndMergeMainOrMaster();
                await refresh();
                return [{ type: SidebarCommandType.SetStatus, payload: GIT_FETCH_AND_MERGE_STATUS }];
            case 'new_branch':
                return [{ type: SidebarCommandType.FocusTarget, payload: 'open_branch_prompt' }];
            case 'search_branches':
                return [{ type: SidebarCommandType.FocusTarget, payload: 'open_branch_search_prompt' }];
            case 'clone':
                return [{ type: SidebarCommandType.FocusTarget, payload: 'open_clone_prompt' }];
            case 'clone_recursive':
                return [{ type: SidebarCommandType.FocusTarget, payload: 'open_clone_recursive_prompt' }];
        }
        return [];
    }
}
