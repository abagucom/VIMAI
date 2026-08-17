import { GitItem, GitItemType } from '../core/git.types.js';
import * as constants from '../core/git.constants.js';

export class GitViewBuilder {
    static buildItems(status: any, branches: any, currentBranch: string, searchQuery: string = '', remoteSummary: string = ''): GitItem[] {
        const items: GitItem[] = [];

        items.push({ type: GitItemType.Header, label: `Branch: ${currentBranch}${remoteSummary}` });

        // Actions
        items.push({ type: GitItemType.Header, label: constants.GIT_ACTIONS_HEADER });
        items.push({ type: GitItemType.Action, label: constants.GIT_REFRESH_LABEL, payload: 'refresh' });
        items.push({ type: GitItemType.Action, label: constants.GIT_FETCH_LABEL, payload: 'fetch' });
        items.push({ type: GitItemType.Action, label: constants.GIT_PULL_LABEL, payload: 'pull' });
        items.push({ type: GitItemType.Action, label: constants.GIT_PUSH_LABEL, payload: 'push' });
        items.push({ type: GitItemType.Action, label: constants.GIT_STAGE_ALL_LABEL, payload: 'stage_all' });
        items.push({ type: GitItemType.Action, label: constants.GIT_STAGE_ALL_TRACKED_LABEL, payload: 'stage_all_tracked' });
        items.push({ type: GitItemType.Action, label: constants.GIT_UNSTAGE_ALL_LABEL, payload: 'unstage_all' });
        items.push({ type: GitItemType.Action, label: constants.GIT_COMMIT_LABEL, payload: 'commit' });
        items.push({ type: GitItemType.Action, label: constants.GIT_COMMIT_ALL_MODIFIED_LABEL, payload: 'commit_all_modified' });
        items.push({ type: GitItemType.Action, label: constants.GIT_COMMIT_ALL_LABEL, payload: 'commit_all' });
        items.push({ type: GitItemType.Action, label: constants.GIT_UNDO_LAST_COMMIT_LABEL, payload: 'undo_last_commit' });
        items.push({ type: GitItemType.Action, label: constants.GIT_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_LABEL, payload: 'undo_last_commit_unstage_all' });
        items.push({ type: GitItemType.Action, label: constants.GIT_UNDO_LAST_COMMIT_HARD_LABEL, payload: 'undo_last_commit_hard' });
        items.push({ type: GitItemType.Action, label: constants.GIT_REVERT_TO_LAST_COMMIT_LABEL, payload: 'revert_to_last_commit' });
        items.push({ type: GitItemType.Action, label: constants.GIT_FETCH_AND_MERGE_MAIN_OR_MASTER_LABEL, payload: 'fetch_and_merge_main_or_master' });
        items.push({ type: GitItemType.Action, label: constants.GIT_NEW_BRANCH_LABEL, payload: 'new_branch' });
        items.push({ type: GitItemType.Action, label: constants.GIT_SEARCH_BRANCHES_LABEL, payload: 'search_branches' });
        items.push({ type: GitItemType.Action, label: constants.GIT_CLONE_LABEL, payload: 'clone' });
        items.push({ type: GitItemType.Action, label: constants.GIT_CLONE_RECURSIVE_LABEL, payload: 'clone_recursive' });

        // Staged
        items.push({ type: GitItemType.Header, label: constants.GIT_STAGED_HEADER });
        if (status && status.staged.length > 0) {
            status.staged.forEach((f: string) => items.push({ type: GitItemType.File, label: f, staged: true }));
        } else {
            items.push({ type: GitItemType.Header, label: constants.GIT_EMPTY_STAGED });
        }

        // Unstaged
        items.push({ type: GitItemType.Header, label: constants.GIT_UNSTAGED_HEADER });
        if (status) {
            const unstaged = [...status.modified, ...status.not_added];
            if (unstaged.length > 0) {
                unstaged.forEach((f: string) => items.push({ type: GitItemType.File, label: f, staged: false }));
            } else {
                items.push({ type: GitItemType.Header, label: constants.GIT_EMPTY_UNSTAGED });
            }
        }

        // Branches
        items.push({ type: GitItemType.Header, label: constants.GIT_BRANCHES_HEADER });
        const query = searchQuery.toLowerCase();
        const visibleBranches = branches.all.filter((b: string) => b !== currentBranch && (!query || b.toLowerCase().includes(query)));
        if (visibleBranches.length === 0) {
            items.push({ type: GitItemType.Header, label: constants.GIT_EMPTY_BRANCHES });
        }
        visibleBranches.forEach((branch: string) => {
            items.push({ type: GitItemType.Branch, label: branch });
        });

        return items;
    }

    static buildNoRepositoryItems(): GitItem[] {
        return [
            { type: GitItemType.Header, label: constants.GIT_NO_REPOSITORY_LINE },
            { type: GitItemType.Header, label: constants.GIT_ACTIONS_HEADER },
            { type: GitItemType.Action, label: constants.GIT_CLONE_LABEL, payload: 'clone' },
            { type: GitItemType.Action, label: constants.GIT_CLONE_RECURSIVE_LABEL, payload: 'clone_recursive' },
        ];
    }

    static renderLines(items: GitItem[], selectedIndex: number, diffPreview: string[] = []): string[] {
        const lines = items.map((item, i) => {
            const marker = i === selectedIndex ? constants.GIT_SELECTED_MARKER : constants.GIT_UNSELECTED_MARKER;
            return `${marker} ${item.label}`;
        });

        if (diffPreview.length > 0) {
            lines.push('');
            lines.push(constants.GIT_DIFF_HEADER);
            diffPreview.forEach(line => {
                let coloredLine = line;
                if (line.startsWith('+')) {
                    coloredLine = `{green-fg}${line}{/green-fg}`;
                } else if (line.startsWith('-')) {
                    coloredLine = `{red-fg}${line}{/red-fg}`;
                }
                lines.push(`  ${coloredLine}`);
            });
        }

        return lines;
    }
}
