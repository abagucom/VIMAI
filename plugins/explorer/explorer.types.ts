export type ExplorerGitStatus = 'modified' | 'staged-added' | 'staged-updated' | 'untracked';

export interface ExplorerEntry {
    path: string;
    isDir: boolean;
    depth: number;
    rootIndex: number;
    scope?: 'workspace' | 'external';
    externalRootPath?: string;
    gitStatus?: ExplorerGitStatus;
}

export interface ExplorerExternalEntry {
    path: string;
    isDir: boolean;
}

export interface ExplorerState {
    expanded: string[];
    roots: string[];
    selected: number;
    externalEntries?: ExplorerExternalEntry[];
}
