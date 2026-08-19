import { ExplorerGitStatus } from '../plugin-explorer/explorer.types.js';

export const GIT_CONFIG_FLAG = '-c';
export const GIT_DIRECTORY_NAME = '.git';
export const GIT_NO_CHANGE_STATUS = ' ';
export const GIT_QUOTE_PATH_OPTION = 'core.quotepath=false';
export const GIT_QUOTED_PATH_DELIMITER = '"';
export const GIT_RENAME_SEPARATOR = ' -> ';
export const GIT_REPO_ROOT_COMMAND = 'rev-parse';
export const GIT_REPO_ROOT_FLAG = '--show-toplevel';
export const GIT_STATUS_COMMAND = 'status';
export const GIT_STATUS_PORCELAIN_FLAG = '--porcelain=1';
export const GIT_STATUS_STAGED_ADDED = 'A';
export const GIT_STATUS_UNTRACKED = '?';
export const GIT_STATUS_UNTRACKED_FLAG = '--untracked-files=all';

export const EXPLORER_GIT_STATUS_PRIORITY: Record<ExplorerGitStatus, number> = {
    untracked: 1,
    modified: 2,
    'staged-updated': 3,
    'staged-added': 4,
};

export interface GitPorcelainEntry {
    path: string;
    index: string;
    workingTree: string;
}
