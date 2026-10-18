import { WORKSPACE_SHORTCUT_EXTENSION } from '../../src/system-shortcuts/workspace-shortcut.js';

export const EXPLORER_SIDEBAR_PLUGIN_ID = 'explorer';
export const SIDEBAR_NAV_ORDER = 0;

export const EXPLORER_TREE_SECTION_LABEL = 'Trees';
export const EXPLORER_OPEN_EDITORS_SECTION_LABEL = 'OPEN EDITORS';

export const EXPLORER_GIT_STAGED_ADDED_MARKER = 'A';
export const EXPLORER_GIT_STAGED_UPDATED_MARKER = '*';
export const EXPLORER_GIT_CHANGED_MARKER = '*';
export const EXPLORER_GIT_UNTRACKED_MARKER = 'U';
export const EXPLORER_GIT_EMPTY_MARKER = ' ';
export const EXPLORER_GIT_ACTION_STAGE_ALL_LABEL = 'Stage All';
export const EXPLORER_GIT_ACTION_STAGE_ALL_TRACKED_LABEL = 'Stage All Tracked';
export const EXPLORER_GIT_ACTION_STAGE_ALL_AND_COMMIT_LABEL = 'Stage All and Commit';
export const EXPLORER_GIT_ACTION_STAGE_ALL_TRACKED_AND_COMMIT_LABEL = 'Stage All Tracked and Commit';
export const EXPLORER_GIT_ACTION_COMMIT_STAGED_LABEL = 'Commit Staged';
export const EXPLORER_GIT_ACTION_UNSTAGE_ALL_LABEL = 'Unstage All';
export const EXPLORER_GIT_ACTION_REVERT_ALL_UNSTAGED_LABEL = 'Revert All Unstaged';
export const EXPLORER_GIT_ACTION_STAGED_FILES_LABEL = 'Staged Files';

export const EXPLORER_ACTION_CREATE_FILE_LABEL = '+ New File';
export const EXPLORER_ACTION_CREATE_DIR_LABEL = '+ New Folder';
export const EXPLORER_ACTION_DELETE_LABEL = '🗑 Delete';
export const EXPLORER_ACTION_RESTORE_LABEL = '↺ Restore Deleted';
export const EXPLORER_ACTION_OPEN_WORKSPACE_LABEL = '📁 Open Folder';
export const EXPLORER_ACTION_ADD_EXTERNAL_FOLDER_LABEL = '＋ Add Folder to Workspace';
export const EXPLORER_ACTION_REMOVE_EXTERNAL_FOLDER_LABEL = '− Remove External Folder';

export const EXPLORER_FILE_ACTIONS = [
    { id: 'create-file' as const, label: EXPLORER_ACTION_CREATE_FILE_LABEL },
    { id: 'create-dir' as const, label: EXPLORER_ACTION_CREATE_DIR_LABEL },
    { id: 'delete-item' as const, label: EXPLORER_ACTION_DELETE_LABEL },
    { id: 'restore-item' as const, label: EXPLORER_ACTION_RESTORE_LABEL },
    { id: 'open-workspace' as const, label: EXPLORER_ACTION_OPEN_WORKSPACE_LABEL },
    { id: 'add-external-folder' as const, label: EXPLORER_ACTION_ADD_EXTERNAL_FOLDER_LABEL },
    { id: 'remove-external-folder' as const, label: EXPLORER_ACTION_REMOVE_EXTERNAL_FOLDER_LABEL },
];

export const EXPLORER_SELECTED_MARKER = '>';
export const EXPLORER_UNSELECTED_MARKER = ' ';

export const OPEN_FILE_FOCUS = true;
export const OPEN_FILE_ADD_TO_OPEN_EDITORS = true;
export const PREVIEW_FILE_FOCUS = false;
export const PREVIEW_FILE_ADD_TO_OPEN_EDITORS = false;
export const EXPLORER_DIRECTORY_LABEL = 'dir';
export const EXPLORER_FILE_LABEL = 'file';
export const WORKSPACE_FILE_LABEL = 'workspace file';
export const EXTERNAL_SECTION_LABEL = 'External';
export const WORKSPACE_OPEN_PROMPT = `open workspace> select a ${WORKSPACE_SHORTCUT_EXTENSION} file and press Enter`;
export const WORKSPACE_SAVE_PROMPT = 'save workspace>';
export const WORKSPACE_SAVE_LOCATION_PREFIX = 'location>';
export const EXTERNAL_FILE_PROMPT = 'open file> select a file and press Enter';
export const EXTERNAL_DIR_PROMPT = 'open dir> select a dir and press Enter';
export const EXTERNAL_LOCATION_PREFIX = 'location>';
export const WORKSPACE_EMPTY_NAME_ERROR = 'Workspace file name cannot be empty';
export const WORKSPACE_SLASH_ERROR = 'Workspace file name cannot contain slashes';
export const WORKSPACE_SELECTION_ERROR = `Select a ${WORKSPACE_SHORTCUT_EXTENSION} file.`;
export const EXPLORER_OPEN_ACTION_PROMPT = 'open> f:file | d:dir | w:workspace | Esc:cancel';
export const EXPLORER_OPEN_FILE_ERROR = 'Select a file to open.';
export const EXPLORER_OPEN_DIRECTORY_ERROR = 'Select a dir to open.';
export const EXPLORER_REMOVE_EXTERNAL_ERROR = 'Select an external file or dir to remove.';
export const EXPLORER_GIT_REPOSITORY_ERROR = 'No git repository found for the current explorer root.';
export const EXPLORER_GIT_STAGE_ALL_LOG_PREFIX = 'staged all changes in';
export const EXPLORER_GIT_STAGE_ALL_SUCCESS = 'Staged all changes.';
export const EXPLORER_GIT_STAGE_ALL_TRACKED_LOG_PREFIX = 'staged all tracked changes in';
export const EXPLORER_GIT_STAGE_ALL_TRACKED_SUCCESS = 'Staged all tracked changes.';
export const EXPLORER_GIT_STAGE_ALL_AND_COMMIT_LOG_PREFIX = 'staged all changes and committed in';
export const EXPLORER_GIT_STAGE_ALL_TRACKED_AND_COMMIT_LOG_PREFIX = 'staged all tracked changes and committed in';
export const EXPLORER_GIT_COMMIT_STAGED_LOG_PREFIX = 'committed staged changes in';
export const EXPLORER_GIT_UNSTAGE_ALL_LOG_PREFIX = 'unstaged all changes in';
export const EXPLORER_GIT_UNSTAGE_ALL_SUCCESS = 'Unstaged all changes.';
export const EXPLORER_GIT_REVERT_ALL_UNSTAGED_LOG_PREFIX = 'reverted all unstaged changes in';
export const EXPLORER_GIT_REVERT_ALL_UNSTAGED_SUCCESS = 'Reverted all unstaged changes.';
export const EXPLORER_GIT_UNSTAGE_SELECTED_LOG_PREFIX = 'unstaged staged files in';
export const EXPLORER_GIT_UNSTAGE_SELECTED_SUCCESS = 'Unstaged selected staged files.';
export const EXPLORER_HEADER_DIVIDER_CHARACTER = '─';
export const EXPLORER_REMOVED_NOTICE_PREFIX = 'removed>';
export const EXPLORER_DELETE_SUCCESS_PREFIX = 'deleted>';
export const EXPLORER_RESTORE_SUCCESS_PREFIX = 'restored>';
export const EXPLORER_DELETE_ERROR_NO_ITEM = 'Select a file or directory to delete.';
export const EXPLORER_RESTORE_ERROR_NOTHING = 'Nothing to restore.';
export const EXPLORER_DELETE_PENDING_PROMPT = 'delete> f:file | d:directory | Esc:cancel';
export const EXPLORER_RESTORE_PENDING_PROMPT = 'restore> f:file | d:directory | Esc:cancel';
export const EXPLORER_SELECTABLE_LOG_SUFFIX = 'is selectable';
export const WORKSPACE_SAVED_NOTICE_PREFIX = 'saved>';
export const WORKSPACE_ERROR_NOTICE_PREFIX = 'error>';
export const EXPLORER_GIT_STAGED_FILES_COLLAPSED_PREFIX = '▸ ';
export const EXPLORER_GIT_STAGED_FILES_EXPANDED_PREFIX = '▾ ';
export const EXPLORER_GIT_STAGED_FILE_INDENT = '  ';
export const EXPLORER_GIT_STAGED_FILE_SELECTED_MARKER = '[x]';
export const EXPLORER_GIT_STAGED_FILE_UNSELECTED_MARKER = '[ ]';
export const EXPLORER_GIT_STAGED_FILES_EMPTY_LABEL = 'No staged files';
export const EXPLORER_GIT_ACTION_MESSAGE_PREFIX = 'msg> ';
export const EXPLORER_GIT_ACTION_MESSAGE_INDENT = '    ';
export const RED_TAG_OPEN = '{red-fg}';
export const RED_TAG_CLOSE = '{/red-fg}';
export const WRAP_BREAK_CHARACTERS = [' ', '/', '\\', '-', '_'];
