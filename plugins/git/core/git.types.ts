export enum GitItemType {
    Action,
    File,
    Header,
    Branch,
    Diff
}

export interface GitItem {
    type: GitItemType;
    label: string;
    payload?: any;
    staged?: boolean;
}

export enum GitUndoMode {
    Soft = 'soft',
    Mixed = 'mixed',
    Hard = 'hard'
}

export type GitPromptMode = 'search_branches';
