import { GitItem, GitItemType } from './git.types.js';
import * as constants from './git.constants.js';

export class GitViewBuilder {
    static buildItems(status: any, branches: any, currentBranch: string): GitItem[] {
        const items: GitItem[] = [];

        items.push({ type: GitItemType.Header, label: `Branch: ${currentBranch}` });
        
        // Actions
        items.push({ type: GitItemType.Header, label: constants.GIT_ACTIONS_HEADER });
        items.push({ type: GitItemType.Action, label: constants.GIT_REFRESH_LABEL, payload: 'refresh' });
        items.push({ type: GitItemType.Action, label: constants.GIT_STAGE_ALL_LABEL, payload: 'stage_all' });
        items.push({ type: GitItemType.Action, label: constants.GIT_COMMIT_LABEL, payload: 'commit' });
        items.push({ type: GitItemType.Action, label: constants.GIT_PUSH_LABEL, payload: 'push' });
        items.push({ type: GitItemType.Action, label: constants.GIT_PULL_LABEL, payload: 'pull' });

        // Staged
        items.push({ type: GitItemType.Header, label: constants.GIT_STAGED_HEADER });
        if (status.staged.length > 0) {
            status.staged.forEach((f: string) => items.push({ type: GitItemType.File, label: f, staged: true }));
        } else {
            items.push({ type: GitItemType.Header, label: constants.GIT_EMPTY_STAGED });
        }

        // Unstaged
        items.push({ type: GitItemType.Header, label: constants.GIT_UNSTAGED_HEADER });
        const unstaged = [...status.modified, ...status.not_added];
        if (unstaged.length > 0) {
            unstaged.forEach((f: string) => items.push({ type: GitItemType.File, label: f, staged: false }));
        } else {
            items.push({ type: GitItemType.Header, label: constants.GIT_EMPTY_UNSTAGED });
        }

        // Branches
        items.push({ type: GitItemType.Header, label: constants.GIT_BRANCHES_HEADER });
        branches.all.forEach((b: string) => {
            if (b !== currentBranch) {
                items.push({ type: GitItemType.Branch, label: b });
            }
        });

        return items;
    }

    static renderLines(items: GitItem[], selectedIndex: number): string[] {
        return items.map((item, i) => {
            const marker = i === selectedIndex ? constants.GIT_SELECTED_MARKER : constants.GIT_UNSELECTED_MARKER;
            return `${marker} ${item.label}`;
        });
    }
}
