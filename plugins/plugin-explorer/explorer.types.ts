import type { ExplorerGitActionId } from '../plugin-explorer-git/explorer.git-actions.js';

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

export type WorkspaceMode = 'open' | 'save';
export type ExternalPickerMode = 'file' | 'folder';

export type ExplorerFileActionId =
    | 'create-file'
    | 'create-dir'
    | 'delete-item'
    | 'restore-item'
    | 'open-workspace'
    | 'add-external-folder'
    | 'remove-external-folder';

export interface ExplorerFileAction {
    id: ExplorerFileActionId;
    label: string;
}

export type ExplorerSelectableEntry =
    | { kind: 'item'; itemIndex: number }
    | { kind: 'file-action'; actionId: ExplorerFileActionId }
    | { kind: 'action'; actionId: ExplorerGitActionId }
    | { kind: 'staged-file'; filePath: string };

export interface ExplorerContentRow {
    line: string;
    selectableIndex: number | null;
}

export interface ExplorerWorkspaceSnapshot {
    roots: string[];
    expanded: string[];
    selected: number;
}
