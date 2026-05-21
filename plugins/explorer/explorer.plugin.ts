import {
    BuiltinPluginContext,
    formatLogPath,
    pluginLog,
    SidebarPlugin,
    SidebarCommand,
    SidebarCommandType,
    WorkspaceShortcutPickerPlugin,
} from '../../src/core/plugins.js';
import { Config } from '../../src/core/config.js';
import { Rect } from '../../src/core/layout.js';
import { EXPLORER_GIT_ACTIONS, ExplorerGitAction, ExplorerGitActionId, ExplorerGitActionRunner } from './explorer.git-actions.js';
import { ExplorerService } from './explorer.service.js';
import { ExplorerViewBuilder } from './view-builder.js';
import { ExplorerEntry, ExplorerExternalEntry } from './explorer.types.js';
import * as constants from './explorer.constants.js';
import * as path from 'path';
import { InputDispatcher } from '../../src/app/input-dispatch.js';
import { WORKSPACE_SHORTCUT_EXTENSION } from '../../src/core/workspace-shortcut.js';

const OPEN_FILE_FOCUS = true;
const OPEN_FILE_ADD_TO_OPEN_EDITORS = true;
const PREVIEW_FILE_FOCUS = false;
const PREVIEW_FILE_ADD_TO_OPEN_EDITORS = false;
const EXPLORER_DIRECTORY_LABEL = 'dir';
const EXPLORER_FILE_LABEL = 'file';
const WORKSPACE_FILE_LABEL = 'workspace file';
const EXTERNAL_SECTION_LABEL = 'External';
const WORKSPACE_OPEN_PROMPT = `open workspace> select a ${WORKSPACE_SHORTCUT_EXTENSION} file and press Enter`;
const WORKSPACE_SAVE_PROMPT = 'save workspace>';
const WORKSPACE_SAVE_LOCATION_PREFIX = 'location>';
const EXTERNAL_FILE_PROMPT = 'open file> select a file and press Enter';
const EXTERNAL_DIR_PROMPT = 'open dir> select a dir and press Enter';
const EXTERNAL_LOCATION_PREFIX = 'location>';
const WORKSPACE_EMPTY_NAME_ERROR = 'Workspace file name cannot be empty';
const WORKSPACE_SLASH_ERROR = 'Workspace file name cannot contain slashes';
const WORKSPACE_SELECTION_ERROR = `Select a ${WORKSPACE_SHORTCUT_EXTENSION} file.`;
const EXPLORER_OPEN_ACTION_PROMPT = 'open> f:file | d:dir | w:workspace | Esc:cancel';
const EXPLORER_OPEN_FILE_ERROR = 'Select a file to open.';
const EXPLORER_OPEN_DIRECTORY_ERROR = 'Select a dir to open.';
const EXPLORER_REMOVE_EXTERNAL_ERROR = 'Select an external file or dir to remove.';
const EXPLORER_GIT_REPOSITORY_ERROR = 'No git repository found for the current explorer root.';
const EXPLORER_GIT_STAGE_ALL_LOG_PREFIX = 'staged all changes in';
const EXPLORER_GIT_STAGE_ALL_SUCCESS = 'Staged all changes.';
const EXPLORER_GIT_STAGE_ALL_TRACKED_LOG_PREFIX = 'staged all tracked changes in';
const EXPLORER_GIT_STAGE_ALL_TRACKED_SUCCESS = 'Staged all tracked changes.';
const EXPLORER_GIT_STAGE_ALL_AND_COMMIT_LOG_PREFIX = 'staged all changes and committed in';
const EXPLORER_GIT_STAGE_ALL_AND_COMMIT_SUCCESS = 'Staged all changes and committed.';
const EXPLORER_GIT_STAGE_ALL_TRACKED_AND_COMMIT_LOG_PREFIX = 'staged all tracked changes and committed in';
const EXPLORER_GIT_STAGE_ALL_TRACKED_AND_COMMIT_SUCCESS = 'Staged all tracked changes and committed.';
const EXPLORER_GIT_COMMIT_STAGED_LOG_PREFIX = 'committed staged changes in';
const EXPLORER_GIT_COMMIT_STAGED_SUCCESS = 'Committed staged changes.';
const EXPLORER_GIT_UNSTAGE_ALL_LOG_PREFIX = 'unstaged all changes in';
const EXPLORER_GIT_UNSTAGE_ALL_SUCCESS = 'Unstaged all changes.';
const EXPLORER_GIT_REVERT_ALL_UNSTAGED_LOG_PREFIX = 'reverted all unstaged changes in';
const EXPLORER_GIT_REVERT_ALL_UNSTAGED_SUCCESS = 'Reverted all unstaged changes.';
const EXPLORER_GIT_UNSTAGE_SELECTED_LOG_PREFIX = 'unstaged staged files in';
const EXPLORER_GIT_UNSTAGE_SELECTED_SUCCESS = 'Unstaged selected staged files.';
const EXPLORER_HEADER_DIVIDER_CHARACTER = '─';
const EXPLORER_REMOVED_NOTICE_PREFIX = 'removed>';
const EXPLORER_DELETE_SUCCESS_PREFIX = 'deleted>';
const EXPLORER_RESTORE_SUCCESS_PREFIX = 'restored>';
const EXPLORER_DELETE_ERROR_NO_ITEM = 'Select a file or directory to delete.';
const EXPLORER_RESTORE_ERROR_NOTHING = 'Nothing to restore.';
const EXPLORER_DELETE_PENDING_PROMPT = 'delete> f:file | d:directory | Esc:cancel';
const EXPLORER_RESTORE_PENDING_PROMPT = 'restore> f:file | d:directory | Esc:cancel';
const EXPLORER_SELECTABLE_LOG_SUFFIX = 'is selectable';
const WORKSPACE_SAVED_NOTICE_PREFIX = 'saved>';
const WORKSPACE_ERROR_NOTICE_PREFIX = 'error>';
const EXPLORER_GIT_STAGED_FILES_COLLAPSED_PREFIX = '▶ ';
const EXPLORER_GIT_STAGED_FILES_EXPANDED_PREFIX = '▼ ';
const EXPLORER_GIT_STAGED_FILE_INDENT = '  ';
const EXPLORER_GIT_STAGED_FILE_SELECTED_MARKER = '[x]';
const EXPLORER_GIT_STAGED_FILE_UNSELECTED_MARKER = '[ ]';
const EXPLORER_GIT_STAGED_FILES_EMPTY_LABEL = 'No staged files';
const EXPLORER_GIT_ACTION_MESSAGE_PREFIX = 'msg> ';
const EXPLORER_GIT_ACTION_MESSAGE_INDENT = '    ';
const RED_TAG_OPEN = '{red-fg}';
const RED_TAG_CLOSE = '{/red-fg}';
const WRAP_BREAK_CHARACTERS = [' ', '/', '\\', '-', '_'];

type WorkspaceMode = 'open' | 'save';
type ExternalPickerMode = 'file' | 'folder';

type ExplorerSelectableEntry =
    | { kind: 'item'; itemIndex: number }
    | { kind: 'action'; actionId: ExplorerGitActionId }
    | { kind: 'staged-file'; filePath: string };

interface ExplorerContentRow {
    line: string;
    selectableIndex: number | null;
}

interface ExplorerWorkspaceSnapshot {
    roots: string[];
    expanded: string[];
    selected: number;
}

export const pluginId = constants.EXPLORER_SIDEBAR_PLUGIN_ID;
export const pluginOrder = 10;

export function createBuiltinPlugin(context: BuiltinPluginContext): ExplorerPlugin {
    return new ExplorerPlugin(context.workspaceRoot);
}

export class ExplorerPlugin implements SidebarPlugin, WorkspaceShortcutPickerPlugin {
    id = pluginId;
    label = 'explorer';
    private service: ExplorerService;
    private roots: string[];
    private expanded: Set<string> = new Set();
    private items: ExplorerEntry[] = [];
    private workspaceItemCount: number = 0;
    private externalEntries: ExplorerExternalEntry[] = [];
    private selected: number = 0;
    private createMode: 'file' | 'dir' | null = null;
    private createName: string = '';
    private openPending: boolean = false;
    private prefixPending: boolean = false;
    private refreshPromise: Promise<void> = Promise.resolve();
    private workspaceMode: WorkspaceMode | null = null;
    private externalPickerMode: ExternalPickerMode | null = null;
    private workspaceSnapshot: ExplorerWorkspaceSnapshot | null = null;
    private workspaceSaveName: string = '';
    private workspaceNotice: string = '';
    private renderedPrefixLineCount: number = 0;
    private suppressNextSelectEvent: boolean = false;
    private directoryTransitionInFlight: boolean = false;
    private gitActionRunner: ExplorerGitActionRunner;
    private stagedFilesExpanded: boolean = false;
    private stagedFiles: string[] = [];
    private selectedStagedFiles: Set<string> = new Set();
    private gitActionMessages: Partial<Record<ExplorerGitActionId, string>> = {};
    private deletePending: boolean = false;
    private restorePending: boolean = false;
    private deletedStack: { originalPath: string; trashPath: string; isDir: boolean }[] = [];
    private lastRenderedContentRows: ExplorerContentRow[] = [];
    private lastRenderedInnerWidth: number = 80;

    constructor(cwd: string) {
        this.gitActionRunner = new ExplorerGitActionRunner();
        this.service = new ExplorerService();
        this.roots = [cwd];
        void this.scheduleRefresh();
    }

    commandLabel() { return 'explorer'; }

    waitUntilReady(): Promise<void> {
        return this.refreshPromise;
    }

    private log(message: string): void {
        pluginLog(this.id, message);
    }

    private describePath(targetPath: string): string {
        return formatLogPath(this.roots[0] || process.cwd(), targetPath);
    }

    async refresh() {
        const scannedItems = this.filterItemsForMode(await this.service.scanRoots(this.roots, this.expanded));
        const externalItems = this.shouldRenderExternalEntries()
            ? await this.buildExternalItems()
            : [];
        const gitStatusRoots = [...this.roots, ...this.externalEntries.map(entry => entry.path)];

        this.workspaceItemCount = scannedItems.length;
        this.items = await this.service.decorateGitStatuses([...scannedItems, ...externalItems], gitStatusRoots);
        await this.refreshGitActionState();
        this.lastRenderedContentRows = [];
        const selectableCount = this.currentSelectableCount();
        if (selectableCount === 0) {
            this.selected = -1;
        } else if (this.selected >= selectableCount) {
            this.selected = selectableCount - 1;
        }
    }

    renderLines(innerWidth: number): string[] {
        const prefixLines = this.buildPrefixLines(innerWidth);
        this.renderedPrefixLineCount = prefixLines.length;
        this.lastRenderedInnerWidth = innerWidth;
        this.lastRenderedContentRows = this.buildContentRows(innerWidth);
        return [...prefixLines, ...this.lastRenderedContentRows.map(row => row.line)];
    }

    selectedIndex(): number | null {
        if (this.selected < 0 || this.selected >= this.currentSelectableCount()) {
            return null;
        }

        const rowIndex = this.currentContentRows().findIndex(row => row.selectableIndex === this.selected);
        return rowIndex < 0 ? null : this.nonItemPrefixLineCount() + rowIndex;
    }

    async beginWorkspaceShortcutSave(browserRoot: string, defaultFileName: string): Promise<void> {
        await this.enterWorkspaceMode('save', browserRoot, defaultFileName);
    }

    async beginWorkspaceShortcutOpen(browserRoot: string): Promise<void> {
        await this.enterWorkspaceMode('open', browserRoot, '');
    }

    async beginExternalFilePicker(browserRoot: string): Promise<void> {
        await this.enterExternalPickerMode('file', browserRoot);
    }

    async beginExternalFolderPicker(browserRoot: string): Promise<void> {
        await this.enterExternalPickerMode('folder', browserRoot);
    }

    async completeWorkspaceShortcutSave(savedPath: string): Promise<void> {
        this.workspaceNotice = `${WORKSPACE_SAVED_NOTICE_PREFIX} Workspace saved to ${savedPath}.`;
        this.renderedPrefixLineCount = 0;
        this.suppressNextSelectEvent = true;

        if (this.workspaceMode === 'save') {
            await this.exitWorkspaceMode(true);
            return;
        }

        await this.scheduleRefresh();
    }

    async failWorkspaceShortcutSave(message: string): Promise<void> {
        this.workspaceNotice = `${WORKSPACE_ERROR_NOTICE_PREFIX} ${message}`;
        this.renderedPrefixLineCount = 0;
        this.suppressNextSelectEvent = true;
        await this.scheduleRefresh();
    }

    async removeSelectedExternalEntry(): Promise<SidebarCommand[]> {
        const item = this.selectedItem();
        if (!item || item.scope !== 'external') {
            this.workspaceNotice = `${WORKSPACE_ERROR_NOTICE_PREFIX} ${EXPLORER_REMOVE_EXTERNAL_ERROR}`;
            this.renderedPrefixLineCount = 0;
            this.suppressNextSelectEvent = true;
            await this.scheduleRefresh();
            return [];
        }

        const externalRootPath = item.externalRootPath ?? item.path;
        const externalEntry = this.externalEntries.find(entry => entry.path === externalRootPath);
        if (!externalEntry) {
            this.workspaceNotice = `${WORKSPACE_ERROR_NOTICE_PREFIX} ${EXPLORER_REMOVE_EXTERNAL_ERROR}`;
            this.renderedPrefixLineCount = 0;
            this.suppressNextSelectEvent = true;
            await this.scheduleRefresh();
            return [];
        }

        this.externalEntries = this.externalEntries.filter(entry => entry.path !== externalRootPath);
        for (const expandedPath of Array.from(this.expanded)) {
            if (expandedPath === externalRootPath || expandedPath.startsWith(`${externalRootPath}${path.sep}`)) {
                this.expanded.delete(expandedPath);
            }
        }

        this.workspaceNotice = `${EXPLORER_REMOVED_NOTICE_PREFIX} Removed external ${externalEntry.isDir ? 'dir' : 'file'} ${externalRootPath}`;
        this.renderedPrefixLineCount = 0;
        this.suppressNextSelectEvent = true;
        await this.scheduleRefresh();
        this.log(`removed external ${externalEntry.isDir ? EXPLORER_DIRECTORY_LABEL : EXPLORER_FILE_LABEL} ${externalRootPath}`);
        return [];
    }

    async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        const shortcuts = config.explorer.shortcuts;

        if (this.workspaceMode === 'save') {
            return this.handleWorkspaceSaveKey(ch, key, shortcuts);
        }

        if (this.workspaceMode === 'open') {
            return this.handleWorkspaceOpenKey(key, shortcuts);
        }

        if (this.externalPickerMode === 'file') {
            return this.handleExternalFilePickerKey(key, shortcuts);
        }

        if (this.externalPickerMode === 'folder') {
            return this.handleExternalFolderPickerKey(key, shortcuts);
        }

        if (this.openPending) {
            return this.handleOpenPendingKey(key, shortcuts);
        }

        if (this.createMode) {
            if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
                this.createMode = null;
                this.createName = '';
            } else if (key.name === 'enter') {
                return this.commitCreate();
            } else if (key.name === 'backspace') {
                this.createName = this.createName.slice(0, -1);
            } else if (ch && ch.length === 1) {
                this.createName += ch;
            }
            return [];
        }

        if (this.deletePending) {
            if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_delete_file)) {
                this.deletePending = false;
                return this.commitDelete('file');
            } else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_delete_dir)) {
                this.deletePending = false;
                return this.commitDelete('dir');
            } else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
                this.deletePending = false;
            }
            return [];
        }

        if (this.restorePending) {
            if (
                InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_restore_file) ||
                InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_restore_dir)
            ) {
                this.restorePending = false;
                return this.commitRestore();
            } else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
                this.restorePending = false;
            }
            return [];
        }

        if (this.prefixPending) {
            if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_create_file)) {
                this.createMode = 'file';
                this.prefixPending = false;
            } else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_create_dir)) {
                this.createMode = 'dir';
                this.prefixPending = false;
            } else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
                this.prefixPending = false;
            }
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_create_dir_prefix)) {
            this.openPending = false;
            this.deletePending = false;
            this.restorePending = false;
            this.prefixPending = true;
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_delete_prefix)) {
            this.openPending = false;
            this.prefixPending = false;
            this.restorePending = false;
            this.deletePending = true;
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_restore_prefix)) {
            this.openPending = false;
            this.prefixPending = false;
            this.deletePending = false;
            this.restorePending = true;
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open_prefix)) {
            this.prefixPending = false;
            this.deletePending = false;
            this.restorePending = false;
            this.openPending = true;
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_up)) {
            return this.moveSelection(-1);
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_down)) {
            return this.moveSelection(1);
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_parent)) {
            return this.handleNavigateLeft();
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_toggle)) {
            return this.toggleSelectedDirectory();
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_remove_external)) {
            return this.removeSelectedExternalEntry();
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open)) {
            return this.handleRight(config);
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_select)) {
            return this.handleSelectedItem(config);
        }

        return [];
    }

    private async handleWorkspaceSaveKey(
        ch: string,
        key: any,
        shortcuts: Config['explorer']['shortcuts'],
    ): Promise<SidebarCommand[]> {
        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
            await this.exitWorkspaceMode(true);
            return [];
        }

        if (key.name === 'enter') {
            return this.commitWorkspaceSave();
        }

        if (key.name === 'backspace') {
            this.workspaceSaveName = this.workspaceSaveName.slice(0, -1);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_up)) {
            this.moveSelectionWithoutPreview(-1);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_down)) {
            this.moveSelectionWithoutPreview(1);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_parent)) {
            await this.navigateLeftLocally();
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_toggle)) {
            await this.toggleSelectedDirectoryLocally();
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open)) {
            await this.rebaseIntoSelectedDirectoryLocally();
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_select) && key.name !== 'enter') {
            await this.rebaseIntoSelectedDirectoryLocally();
            return [];
        }

        if (ch && ch.length === 1) {
            this.workspaceSaveName += ch;
        }

        return [];
    }

    private async handleWorkspaceOpenKey(
        key: any,
        shortcuts: Config['explorer']['shortcuts'],
    ): Promise<SidebarCommand[]> {
        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
            await this.exitWorkspaceMode(true);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_up)) {
            this.moveSelectionWithoutPreview(-1);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_down)) {
            this.moveSelectionWithoutPreview(1);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_parent)) {
            await this.navigateLeftLocally();
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_toggle)) {
            await this.toggleSelectedDirectoryLocally();
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open)) {
            return this.handleWorkspaceOpenSecondaryAction();
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_select)) {
            return this.handleWorkspaceOpenPrimaryAction();
        }

        return [];
    }

    private async handleOpenPendingKey(
        key: any,
        shortcuts: Config['explorer']['shortcuts'],
    ): Promise<SidebarCommand[]> {
        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
            this.openPending = false;
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open_file)) {
            this.openPending = false;
            return [{ type: SidebarCommandType.OpenExternalFilePicker }];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open_dir)) {
            this.openPending = false;
            return [{ type: SidebarCommandType.OpenExternalFolderPicker }];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open_workspace)) {
            this.openPending = false;
            return [{ type: SidebarCommandType.OpenWorkspacePicker }];
        }

        return [];
    }

    private async handleExternalFilePickerKey(
        key: any,
        shortcuts: Config['explorer']['shortcuts'],
    ): Promise<SidebarCommand[]> {
        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
            await this.exitExternalPickerMode(true);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_up)) {
            this.moveSelectionWithoutPreview(-1);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_down)) {
            this.moveSelectionWithoutPreview(1);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_parent)) {
            await this.navigateLeftLocally();
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_toggle)) {
            await this.toggleSelectedDirectoryLocally();
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open)) {
            return this.handleExternalFileSecondaryAction();
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_select)) {
            return this.handleExternalFilePrimaryAction();
        }

        return [];
    }

    private async handleExternalFolderPickerKey(
        key: any,
        shortcuts: Config['explorer']['shortcuts'],
    ): Promise<SidebarCommand[]> {
        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_cancel)) {
            await this.exitExternalPickerMode(true);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_up)) {
            this.moveSelectionWithoutPreview(-1);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_down)) {
            this.moveSelectionWithoutPreview(1);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_parent)) {
            await this.navigateLeftLocally();
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_toggle)) {
            await this.toggleSelectedDirectoryLocally();
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open)) {
            await this.rebaseIntoSelectedDirectoryLocally();
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_select)) {
            return this.confirmExternalFolderSelection();
        }

        return [];
    }

    private async commitCreate(): Promise<SidebarCommand[]> {
        const currentName = this.createName;
        if (!currentName || currentName.includes('/')) {
            const error = !currentName ? "Name cannot be empty" : "Name cannot contain slashes";
            this.createMode = null;
            this.createName = '';
            return [{ type: SidebarCommandType.SetError, payload: error }];
        }
        const item = this.selectedItem();
        const baseDir = (item && item.isDir) ? item.path : this.roots[0];
        const createdPath = path.join(baseDir, this.createName);
        const createMode = this.createMode;

        await this.service.createEntry(baseDir, this.createName, this.createMode === 'dir');
        this.createMode = null;
        this.createName = '';
        await this.scheduleRefresh();
        this.log(`created ${createMode === 'dir' ? EXPLORER_DIRECTORY_LABEL : EXPLORER_FILE_LABEL} ${this.describePath(createdPath)}`);
        return [];
    }

    private async commitDelete(mode: 'file' | 'dir'): Promise<SidebarCommand[]> {
        const item = this.selectedItem();
        if (!item) {
            return [{ type: SidebarCommandType.SetError, payload: EXPLORER_DELETE_ERROR_NO_ITEM }];
        }

        const expectedIsDir = mode === 'dir';
        if (item.isDir !== expectedIsDir) {
            return [{ type: SidebarCommandType.SetError, payload: EXPLORER_DELETE_ERROR_NO_ITEM }];
        }

        try {
            const trashPath = await this.service.deleteEntry(item.path);
            this.deletedStack.push({ originalPath: item.path, trashPath, isDir: item.isDir });
            await this.scheduleRefresh();
            this.log(`deleted ${item.isDir ? EXPLORER_DIRECTORY_LABEL : EXPLORER_FILE_LABEL} ${this.describePath(item.path)}`);
            this.workspaceNotice = `${EXPLORER_DELETE_SUCCESS_PREFIX} ${path.basename(item.path)}`;
            this.renderedPrefixLineCount = 0;
            this.suppressNextSelectEvent = true;
            return [];
        } catch (e: any) {
            return [{ type: SidebarCommandType.SetError, payload: e.message }];
        }
    }

    private async commitRestore(): Promise<SidebarCommand[]> {
        const entry = this.deletedStack.pop();
        if (!entry) {
            return [{ type: SidebarCommandType.SetError, payload: EXPLORER_RESTORE_ERROR_NOTHING }];
        }

        try {
            await this.service.restoreEntry(entry.trashPath, entry.originalPath);
            await this.scheduleRefresh();
            this.log(`restored ${entry.isDir ? EXPLORER_DIRECTORY_LABEL : EXPLORER_FILE_LABEL} ${this.describePath(entry.originalPath)}`);
            this.workspaceNotice = `${EXPLORER_RESTORE_SUCCESS_PREFIX} ${path.basename(entry.originalPath)}`;
            this.renderedPrefixLineCount = 0;
            this.suppressNextSelectEvent = true;
            return [];
        } catch (e: any) {
            return [{ type: SidebarCommandType.SetError, payload: e.message }];
        }
    }

    private async commitWorkspaceSave(): Promise<SidebarCommand[]> {
        const currentName = this.workspaceSaveName.trim();
        if (!currentName) {
            return [{ type: SidebarCommandType.SetError, payload: WORKSPACE_EMPTY_NAME_ERROR }];
        }

        if (currentName.includes('/') || currentName.includes('\\')) {
            return [{ type: SidebarCommandType.SetError, payload: WORKSPACE_SLASH_ERROR }];
        }

        const targetPath = path.join(this.currentWorkspaceRoot(), this.workspaceFileName(currentName));
        this.suppressNextSelectEvent = true;
        this.log(`saving ${WORKSPACE_FILE_LABEL} ${this.describePath(targetPath)}`);
        return [{ type: SidebarCommandType.SaveWorkspaceFile, payload: { path: targetPath } }];
    }

    private async handleWorkspaceOpenPrimaryAction(): Promise<SidebarCommand[]> {
        const item = this.selectedItem();
        if (!item) {
            return [];
        }

        if (item.isDir) {
            await this.rebaseIntoSelectedDirectoryLocally();
            return [];
        }

        return this.openSelectedWorkspaceFile();
    }

    private async handleWorkspaceOpenSecondaryAction(): Promise<SidebarCommand[]> {
        const item = this.selectedItem();
        if (!item) {
            return [];
        }

        if (item.isDir) {
            await this.expandSelectedDirectoryLocally();
            return [];
        }

        return this.openSelectedWorkspaceFile();
    }

    private async handleExternalFilePrimaryAction(): Promise<SidebarCommand[]> {
        const item = this.selectedItem();
        if (!item) {
            return [];
        }

        if (item.isDir) {
            await this.rebaseIntoSelectedDirectoryLocally();
            return [];
        }

        return this.confirmExternalFileSelection();
    }

    private async handleExternalFileSecondaryAction(): Promise<SidebarCommand[]> {
        const item = this.selectedItem();
        if (!item) {
            return [];
        }

        if (item.isDir) {
            await this.expandSelectedDirectoryLocally();
            return [];
        }

        return this.confirmExternalFileSelection();
    }

    private openSelectedWorkspaceFile(): SidebarCommand[] {
        const item = this.selectedItem();
        if (!item || item.isDir) {
            return [];
        }

        if (!this.isWorkspaceFile(item.path)) {
            return [{ type: SidebarCommandType.SetError, payload: WORKSPACE_SELECTION_ERROR }];
        }

        this.log(`opening ${WORKSPACE_FILE_LABEL} ${this.describePath(item.path)}`);
        return [{ type: SidebarCommandType.OpenWorkspaceFile, payload: { path: item.path } }];
    }

    private async showParentFolder(): Promise<SidebarCommand[]> {
        const currentRoot = this.roots[0];
        if (!currentRoot) {
            return [];
        }

        const parentPath = path.dirname(currentRoot);
        if (parentPath === currentRoot) {
            return [];
        }

        return this.runDirectoryTransition(async () => {
            this.roots = [parentPath];
            this.expanded.clear();
            this.selected = 0;
            this.suppressNextSelectEvent = true;
            await this.scheduleRefresh();

            return [{ type: SidebarCommandType.SetWorkspacePath, payload: parentPath }];
        }, []);
    }

    private async handleNavigateLeft(): Promise<SidebarCommand[]> {
        const stagedFilePath = this.selectedStagedFilePath();
        if (stagedFilePath) {
            this.selectGitAction('staged-files');
            return [];
        }

        const selectedGitAction = this.selectedGitAction();
        if (selectedGitAction?.id === 'staged-files') {
            if (!this.stagedFilesExpanded) {
                return [];
            }

            this.stagedFilesExpanded = false;
            await this.scheduleRefresh();
            return [];
        }

        if (selectedGitAction) {
            return [];
        }

        const item = this.selectedItem();
        if (item?.isDir && this.expanded.has(item.path)) {
            this.expanded.delete(item.path);
            await this.scheduleRefresh();
            this.log(`collapsed ${this.describePath(item.path)}`);
            return [];
        }

        if (item?.scope === 'external') {
            return this.handleExternalNavigateLeft(item);
        }

        return this.showParentFolder();
    }

    private async toggleSelectedDirectory(): Promise<SidebarCommand[]> {
        const stagedFilePath = this.selectedStagedFilePath();
        if (stagedFilePath) {
            this.toggleStagedFileSelection(stagedFilePath);
            return [];
        }

        const selectedGitAction = this.selectedGitAction();
        if (selectedGitAction?.id === 'staged-files') {
            this.stagedFilesExpanded = !this.stagedFilesExpanded;
            await this.scheduleRefresh();
            return [];
        }

        const item = this.selectedItem();
        if (!item?.isDir) {
            return [];
        }

        if (this.expanded.has(item.path)) {
            this.expanded.delete(item.path);
            await this.scheduleRefresh();
            this.log(`collapsed ${this.describePath(item.path)}`);
        } else {
            this.expanded.add(item.path);
            await this.scheduleRefresh();
            this.log(`expanded ${this.describePath(item.path)}`);
        }
        return [];
    }

    private async handleRight(config: Config): Promise<SidebarCommand[]> {
        if (this.selectedStagedFilePath()) {
            return [];
        }

        const selectedGitAction = this.selectedGitAction();
        if (selectedGitAction) {
            if (selectedGitAction.id === 'staged-files') {
                if (!this.stagedFilesExpanded) {
                    this.stagedFilesExpanded = true;
                    await this.scheduleRefresh();
                }

                return [];
            }

            return this.executeGitAction(selectedGitAction.id, config);
        }

        const item = this.selectedItem();
        if (!item) return [];
        if (item.isDir) {
            if (!this.expanded.has(item.path)) {
                this.expanded.add(item.path);
                await this.scheduleRefresh();
                this.log(`expanded ${this.describePath(item.path)}`);
            }
        } else {
            return this.buildOpenFileCommand(item.path, PREVIEW_FILE_FOCUS, OPEN_FILE_ADD_TO_OPEN_EDITORS);
        }
        return [];
    }

    private async handleSelectedItem(config: Config): Promise<SidebarCommand[]> {
        const stagedFilePath = this.selectedStagedFilePath();
        if (stagedFilePath) {
            return this.unstageSelectedStagedFiles();
        }

        const selectedGitAction = this.selectedGitAction();
        if (selectedGitAction) {
            if (selectedGitAction.id === 'staged-files') {
                this.stagedFilesExpanded = !this.stagedFilesExpanded;
                await this.scheduleRefresh();
                return [];
            }

            return this.executeGitAction(selectedGitAction.id, config);
        }

        const item = this.selectedItem();
        if (!item) return [];
        if (item.isDir) {
            if (item.scope === 'external') {
                await this.toggleSelectedDirectory();
                return [];
            }

            return this.runDirectoryTransition(async () => {
                this.roots = [item.path];
                this.expanded.clear();
                this.selected = 0;
                this.suppressNextSelectEvent = true;
                await this.scheduleRefresh();
                return [{ type: SidebarCommandType.SetWorkspacePath, payload: item.path }];
            }, []);
        } else {
            return this.buildOpenFileCommand(item.path, OPEN_FILE_FOCUS, OPEN_FILE_ADD_TO_OPEN_EDITORS);
        }
    }

    async handleSelect(index: number): Promise<SidebarCommand[]> {
        if (this.shouldIgnoreSelectEvent(index)) {
            this.suppressNextSelectEvent = false;
            return [];
        }

        const rowIndex = index - this.nonItemPrefixLineCount();
        const row = rowIndex >= 0 ? this.currentContentRows()[rowIndex] : null;
        const itemIndex = row?.selectableIndex ?? -1;

        if (itemIndex < 0 || itemIndex >= this.currentSelectableCount()) {
            return [];
        }

        this.selected = itemIndex;

        if (this.workspaceMode || this.externalPickerMode) {
            return [];
        }

        return this.previewSelectedItem();
    }

    private shouldIgnoreSelectEvent(index: number): boolean {
        if (!this.suppressNextSelectEvent) {
            return false;
        }

        const expectedIndex = this.selectedIndex();
        if (expectedIndex === null) {
            return true;
        }

        return index === expectedIndex;
    }

    private moveSelection(delta: number): SidebarCommand[] {
        const selectableCount = this.currentSelectableCount();
        if (selectableCount === 0) {
            return [];
        }

        this.selected = this.selected < 0
            ? (delta > 0 ? 0 : selectableCount - 1)
            : (this.selected + delta + selectableCount) % selectableCount;
        return this.previewSelectedItem();
    }

    private previewSelectedItem(): SidebarCommand[] {
        if (this.selectedGitAction() || this.selectedStagedFilePath()) {
            return [];
        }

        const item = this.selectedItem();
        if (!item) {
            return [];
        }

        if (item.isDir) {
            this.logSelectableDirectory(item.path);
            return [];
        }

        return this.buildOpenFileCommand(item.path, PREVIEW_FILE_FOCUS, PREVIEW_FILE_ADD_TO_OPEN_EDITORS);
    }

    private logSelectableDirectory(targetPath: string): void {
        this.log(`${this.describePath(targetPath)} ${EXPLORER_SELECTABLE_LOG_SUFFIX}`);
    }

    private async runDirectoryTransition<T>(action: () => Promise<T>, fallback: T): Promise<T> {
        if (this.directoryTransitionInFlight) {
            return fallback;
        }

        this.directoryTransitionInFlight = true;

        try {
            return await action();
        } finally {
            this.directoryTransitionInFlight = false;
        }
    }

    private buildOpenFileCommand(filePath: string, focus: boolean, addToOpenEditors: boolean): SidebarCommand[] {
        return [{
            type: SidebarCommandType.OpenFile,
            payload: { path: filePath, focus, add_to_open_editors: addToOpenEditors }
        }];
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
        this.workspaceMode = null;
        this.workspaceSnapshot = null;
        this.workspaceSaveName = '';
        this.workspaceNotice = '';
        this.renderedPrefixLineCount = 0;
        this.createMode = null;
        this.createName = '';
        this.openPending = false;
        this.prefixPending = false;
        this.deletePending = false;
        this.restorePending = false;
        this.externalPickerMode = null;
        this.suppressNextSelectEvent = false;
        if (state) {
            this.expanded = new Set(state.expanded || []);
            this.roots = state.roots || [cwd];
            this.selected = state.selected || 0;
            this.externalEntries = Array.isArray(state.externalEntries)
                ? state.externalEntries.filter((entry: ExplorerExternalEntry | null | undefined): entry is ExplorerExternalEntry => Boolean(entry?.path && typeof entry.isDir === 'boolean'))
                : [];
        } else {
            this.roots = [cwd];
            this.externalEntries = [];
        }
        void this.scheduleRefresh();
    }

    onRootsChanged(roots: string[]): void {
        if (roots.length === 0) {
            return;
        }

        this.workspaceNotice = '';
        this.renderedPrefixLineCount = 0;
        this.roots = [...roots];
        this.expanded.clear();
        this.selected = 0;
        this.openPending = false;
        this.prefixPending = false;
        this.deletePending = false;
        this.restorePending = false;
        this.createMode = null;
        this.externalPickerMode = null;
        void this.scheduleRefresh().then(() => {
            this.log(`loaded ${this.items.length} entries from ${this.describePath(this.roots[0])}`);
        });
    }

    persistState(): any {
        return {
            expanded: Array.from(this.expanded),
            roots: this.roots,
            selected: this.selected,
            externalEntries: this.externalEntries,
        };
    }

    private filterItemsForMode(items: ExplorerEntry[]): ExplorerEntry[] {
        if (this.workspaceMode === 'save') {
            return items.filter(item => item.isDir);
        }

        if (this.workspaceMode === 'open') {
            return items.filter(item => item.isDir || this.isWorkspaceFile(item.path));
        }

        if (this.externalPickerMode === 'folder') {
            return items.filter(item => item.isDir);
        }

        return items;
    }

    private isWorkspaceFile(filePath: string): boolean {
        return filePath.endsWith(WORKSPACE_SHORTCUT_EXTENSION);
    }

    private workspaceFileName(fileName: string): string {
        return fileName.endsWith(WORKSPACE_SHORTCUT_EXTENSION)
            ? fileName
            : `${fileName}${WORKSPACE_SHORTCUT_EXTENSION}`;
    }

    private currentWorkspaceRoot(): string {
        return this.roots[0] || process.cwd();
    }

    private buildExplorerHeaderDivider(innerWidth: number): string {
        return EXPLORER_HEADER_DIVIDER_CHARACTER.repeat(Math.max(1, innerWidth));
    }

    private nonItemPrefixLineCount(): number {
        if (this.renderedPrefixLineCount > 0) {
            return this.renderedPrefixLineCount;
        }

        const workspaceNoticeLineCount = this.workspaceNotice ? 1 : 0;

        if (this.workspaceMode === 'save') {
            return workspaceNoticeLineCount + 3;
        }

        if (this.externalPickerMode) {
            return workspaceNoticeLineCount + 3;
        }

        if (this.workspaceMode === 'open' || this.createMode || this.openPending || this.prefixPending || this.deletePending || this.restorePending) {
            return workspaceNoticeLineCount + 1;
        }

        return workspaceNoticeLineCount + 2;
    }

    private moveSelectionWithoutPreview(delta: number): void {
        const selectableCount = this.currentSelectableCount();
        if (selectableCount === 0) {
            return;
        }

        const initialIndex = this.selected < 0
            ? (delta > 0 ? 0 : selectableCount - 1)
            : (this.selected + delta + selectableCount) % selectableCount;

        this.selected = initialIndex;
    }

    private async enterWorkspaceMode(mode: WorkspaceMode, browserRoot: string, defaultFileName: string): Promise<void> {
        if (!this.workspaceSnapshot) {
            this.workspaceSnapshot = {
                roots: [...this.roots],
                expanded: Array.from(this.expanded),
                selected: this.selected,
            };
        }

        this.workspaceMode = mode;
        this.workspaceSaveName = defaultFileName;
        this.workspaceNotice = '';
        this.renderedPrefixLineCount = 0;
        this.createMode = null;
        this.createName = '';
        this.openPending = false;
        this.prefixPending = false;
        this.deletePending = false;
        this.restorePending = false;
        this.externalPickerMode = null;
        this.roots = [browserRoot];
        this.expanded.clear();
        this.selected = mode === 'save' ? -1 : 0;
        await this.scheduleRefresh();
    }

    private async enterExternalPickerMode(mode: ExternalPickerMode, browserRoot: string): Promise<void> {
        if (!this.workspaceSnapshot) {
            this.workspaceSnapshot = {
                roots: [...this.roots],
                expanded: Array.from(this.expanded),
                selected: this.selected,
            };
        }

        this.workspaceMode = null;
        this.externalPickerMode = mode;
        this.workspaceSaveName = '';
        this.workspaceNotice = '';
        this.renderedPrefixLineCount = 0;
        this.createMode = null;
        this.createName = '';
        this.openPending = false;
        this.prefixPending = false;
        this.deletePending = false;
        this.restorePending = false;
        this.roots = [browserRoot];
        this.expanded.clear();
        this.selected = 0;
        await this.scheduleRefresh();
    }

    private async exitWorkspaceMode(restoreSnapshot: boolean): Promise<void> {
        const snapshot = this.workspaceSnapshot;
        this.workspaceMode = null;
        this.workspaceSaveName = '';
        this.workspaceSnapshot = null;
        this.renderedPrefixLineCount = 0;

        if (restoreSnapshot && snapshot) {
            this.roots = [...snapshot.roots];
            this.expanded = new Set(snapshot.expanded);
            this.selected = snapshot.selected;
        }

        await this.scheduleRefresh();
    }

    private async exitExternalPickerMode(restoreSnapshot: boolean): Promise<void> {
        const snapshot = this.workspaceSnapshot;
        this.externalPickerMode = null;
        this.workspaceSnapshot = null;
        this.renderedPrefixLineCount = 0;

        if (restoreSnapshot && snapshot) {
            this.roots = [...snapshot.roots];
            this.expanded = new Set(snapshot.expanded);
            this.selected = snapshot.selected;
        }

        await this.scheduleRefresh();
    }

    private async navigateLeftLocally(): Promise<void> {
        const item = this.selectedItem();
        if (item?.isDir && this.expanded.has(item.path)) {
            this.expanded.delete(item.path);
            await this.scheduleRefresh();
            return;
        }

        await this.showParentFolderLocally();
    }

    private async expandSelectedDirectoryLocally(): Promise<void> {
        const item = this.selectedItem();
        if (!item?.isDir || this.expanded.has(item.path)) {
            return;
        }

        this.expanded.add(item.path);
        await this.scheduleRefresh();
    }

    private async toggleSelectedDirectoryLocally(): Promise<void> {
        const item = this.selectedItem();
        if (!item?.isDir) {
            return;
        }

        if (this.expanded.has(item.path)) {
            this.expanded.delete(item.path);
        } else {
            this.expanded.add(item.path);
        }

        await this.scheduleRefresh();
    }

    private async rebaseIntoSelectedDirectoryLocally(): Promise<void> {
        const item = this.selectedItem();
        if (!item?.isDir) {
            return;
        }

        this.roots = [item.path];
        this.expanded.clear();
        this.selected = 0;
        await this.scheduleRefresh();
    }

    private async showParentFolderLocally(): Promise<void> {
        const currentRoot = this.roots[0];
        if (!currentRoot) {
            return;
        }

        const parentPath = path.dirname(currentRoot);
        if (parentPath === currentRoot) {
            return;
        }

        this.roots = [parentPath];
        this.expanded.clear();
        this.selected = 0;
        await this.scheduleRefresh();
    }

    private scheduleRefresh(): Promise<void> {
        this.refreshPromise = this.refresh();
        return this.refreshPromise;
    }

    private buildPrefixLines(innerWidth: number): string[] {
        const prefixLines: string[] = [];

        if (this.workspaceNotice) {
            prefixLines.push(...this.wrapPrefixLine(this.workspaceNotice, innerWidth));
        }

        if (this.workspaceMode === 'save') {
            prefixLines.push(...this.wrapPrefixLine(`${WORKSPACE_SAVE_PROMPT} ${this.workspaceSaveName}_`, innerWidth));
            prefixLines.push(...this.wrapPrefixLine(`${WORKSPACE_SAVE_LOCATION_PREFIX} ${this.currentWorkspaceRoot()}`, innerWidth));
            prefixLines.push(this.buildExplorerHeaderDivider(innerWidth));
            return prefixLines;
        }

        if (this.externalPickerMode === 'file') {
            prefixLines.push(...this.wrapPrefixLine(EXTERNAL_FILE_PROMPT, innerWidth));
            prefixLines.push(...this.wrapPrefixLine(`${EXTERNAL_LOCATION_PREFIX} ${this.currentWorkspaceRoot()}`, innerWidth));
            prefixLines.push(this.buildExplorerHeaderDivider(innerWidth));
            return prefixLines;
        }

        if (this.externalPickerMode === 'folder') {
            prefixLines.push(...this.wrapPrefixLine(EXTERNAL_DIR_PROMPT, innerWidth));
            prefixLines.push(...this.wrapPrefixLine(`${EXTERNAL_LOCATION_PREFIX} ${this.currentWorkspaceRoot()}`, innerWidth));
            prefixLines.push(this.buildExplorerHeaderDivider(innerWidth));
            return prefixLines;
        }

        if (this.workspaceMode === 'open') {
            prefixLines.push(...this.wrapPrefixLine(WORKSPACE_OPEN_PROMPT, innerWidth));
            return prefixLines;
        }

        if (this.createMode) {
            prefixLines.push(...this.wrapPrefixLine(`new ${this.createMode}> ${this.createName}_`, innerWidth));
            return prefixLines;
        }

        if (this.openPending) {
            prefixLines.push(...this.wrapPrefixLine(EXPLORER_OPEN_ACTION_PROMPT, innerWidth));
            return prefixLines;
        }

        if (this.prefixPending) {
            prefixLines.push(...this.wrapPrefixLine('new> d:directory | f:file | Esc:cancel', innerWidth));
            return prefixLines;
        }

        if (this.deletePending) {
            prefixLines.push(...this.wrapPrefixLine(EXPLORER_DELETE_PENDING_PROMPT, innerWidth));
            return prefixLines;
        }

        if (this.restorePending) {
            prefixLines.push(...this.wrapPrefixLine(EXPLORER_RESTORE_PENDING_PROMPT, innerWidth));
            return prefixLines;
        }

        prefixLines.push(...this.wrapPrefixLine(this.currentWorkspaceRoot(), innerWidth));
        prefixLines.push(this.buildExplorerHeaderDivider(innerWidth));
        return prefixLines;
    }

    private wrapPrefixLine(line: string, innerWidth: number): string[] {
        const width = Math.max(1, innerWidth);
        if (line.length <= width || line === this.buildExplorerHeaderDivider(innerWidth)) {
            return [line];
        }

        const wrappedLines: string[] = [];
        let remaining = line;

        while (remaining.length > width) {
            const wrapIndex = this.findWrapIndex(remaining, width);
            wrappedLines.push(remaining.slice(0, wrapIndex).trimEnd());
            remaining = remaining.slice(wrapIndex).trimStart();
        }

        if (remaining) {
            wrappedLines.push(remaining);
        }

        return wrappedLines.length > 0 ? wrappedLines : [''];
    }

    private findWrapIndex(line: string, width: number): number {
        let wrapIndex = width;

        for (const breakCharacter of WRAP_BREAK_CHARACTERS) {
            const characterIndex = line.lastIndexOf(breakCharacter, width - 1);
            if (characterIndex < 0) {
                continue;
            }

            const candidateIndex = breakCharacter === ' ' ? characterIndex : characterIndex + 1;
            if (candidateIndex > Math.floor(width / 2)) {
                wrapIndex = Math.max(wrapIndex === width ? 0 : wrapIndex, candidateIndex);
            }
        }

        return wrapIndex > 0 ? wrapIndex : width;
    }

    private shouldRenderExternalEntries(): boolean {
        return !this.workspaceMode && !this.externalPickerMode;
    }

    private hasExternalSection(): boolean {
        return this.shouldRenderExternalEntries() && this.items.length > this.workspaceItemCount;
    }

    private hasGitActionSection(): boolean {
        return this.currentGitActions().length > 0;
    }

    private currentSelectableCount(): number {
        return this.currentSelectableEntries().length;
    }

    private currentGitActions(): readonly ExplorerGitAction[] {
        return this.workspaceMode || this.externalPickerMode || this.createMode || this.openPending || this.prefixPending || this.deletePending || this.restorePending
            ? []
            : EXPLORER_GIT_ACTIONS;
    }

    private currentSelectableEntries(): ExplorerSelectableEntry[] {
        const entries: ExplorerSelectableEntry[] = this.items.map((_, itemIndex) => ({ kind: 'item', itemIndex }));

        for (const action of this.currentGitActions()) {
            entries.push({ kind: 'action', actionId: action.id });

            if (action.id !== 'staged-files' || !this.stagedFilesExpanded) {
                continue;
            }

            entries.push(...this.stagedFiles.map(filePath => ({ kind: 'staged-file' as const, filePath })));
        }

        return entries;
    }

    private currentSelectableEntry(): ExplorerSelectableEntry | null {
        const entries = this.currentSelectableEntries();
        return this.selected >= 0 && this.selected < entries.length ? entries[this.selected] ?? null : null;
    }

    private selectedItem(): ExplorerEntry | null {
        const entry = this.currentSelectableEntry();
        return entry?.kind === 'item' ? this.items[entry.itemIndex] ?? null : null;
    }

    private selectedGitAction(): ExplorerGitAction | null {
        const entry = this.currentSelectableEntry();
        return entry?.kind === 'action'
            ? this.currentGitActions().find(action => action.id === entry.actionId) ?? null
            : null;
    }

    private selectedStagedFilePath(): string | null {
        const entry = this.currentSelectableEntry();
        return entry?.kind === 'staged-file' ? entry.filePath : null;
    }

    private currentContentRows(): ExplorerContentRow[] {
        return this.lastRenderedContentRows.length > 0
            ? this.lastRenderedContentRows
            : this.buildContentRows(this.lastRenderedInnerWidth);
    }

    private buildContentRows(innerWidth: number): ExplorerContentRow[] {
        const rows: ExplorerContentRow[] = [];
        const workspaceItems = this.items.slice(0, this.workspaceItemCount);
        const externalItems = this.items.slice(this.workspaceItemCount);
        const workspaceSelectedIndex = this.selectedItem()?.scope !== 'external' && this.selected >= 0 && this.selected < this.workspaceItemCount
            ? this.selected
            : -1;
        const externalSelectedIndex = this.selectedItem()?.scope === 'external'
            ? this.selected - this.workspaceItemCount
            : -1;

        for (const line of ExplorerViewBuilder.renderLines(workspaceItems, workspaceSelectedIndex, this.expanded)) {
            rows.push({ line, selectableIndex: rows.filter(row => row.selectableIndex !== null).length });
        }

        if (externalItems.length > 0 && this.shouldRenderExternalEntries()) {
            rows.push({ line: EXTERNAL_SECTION_LABEL, selectableIndex: null });
            for (const line of ExplorerViewBuilder.renderLines(externalItems, externalSelectedIndex, this.expanded)) {
                rows.push({ line, selectableIndex: rows.filter(row => row.selectableIndex !== null).length });
            }
        }

        if (this.hasGitActionSection()) {
            rows.push({ line: this.buildExplorerHeaderDivider(innerWidth), selectableIndex: null });
            rows.push(...this.buildGitActionRows(innerWidth, rows.filter(row => row.selectableIndex !== null).length));
        }

        return rows;
    }

    private buildGitActionRows(innerWidth: number, startSelectableIndex: number): ExplorerContentRow[] {
        const rows: ExplorerContentRow[] = [];
        let selectableIndex = startSelectableIndex;

        for (const action of this.currentGitActions()) {
            const actionSelectableIndex = selectableIndex;
            rows.push({
                line: ExplorerViewBuilder.renderActionLines([this.renderGitActionLabel(action)], actionSelectableIndex === this.selected ? 0 : -1)[0],
                selectableIndex: actionSelectableIndex,
            });
            selectableIndex += 1;

            if (action.id === 'staged-files' && this.stagedFilesExpanded) {
                if (this.stagedFiles.length === 0) {
                    rows.push({
                        line: `${constants.EXPLORER_UNSELECTED_MARKER} ${EXPLORER_GIT_STAGED_FILE_INDENT}${EXPLORER_GIT_STAGED_FILES_EMPTY_LABEL}`,
                        selectableIndex: null,
                    });
                }

                for (const filePath of this.stagedFiles) {
                    rows.push({
                        line: this.buildStagedFileLine(filePath, selectableIndex === this.selected),
                        selectableIndex,
                    });
                    selectableIndex += 1;
                }
            }

            const actionMessage = this.gitActionMessages[action.id];
            if (actionMessage && actionSelectableIndex === this.selected) {
                rows.push(...this.buildGitActionMessageRows(actionMessage, innerWidth));
            }
        }

        return rows;
    }

    private buildStagedFileLine(filePath: string, isFocused: boolean): string {
        const marker = isFocused ? constants.EXPLORER_SELECTED_MARKER : constants.EXPLORER_UNSELECTED_MARKER;
        const selectionMarker = this.selectedStagedFiles.has(filePath)
            ? EXPLORER_GIT_STAGED_FILE_SELECTED_MARKER
            : EXPLORER_GIT_STAGED_FILE_UNSELECTED_MARKER;
        return `${marker} ${EXPLORER_GIT_STAGED_FILE_INDENT}${RED_TAG_OPEN}-${RED_TAG_CLOSE} ${selectionMarker} ${filePath}`;
    }

    private buildGitActionMessageRows(message: string, innerWidth: number): ExplorerContentRow[] {
        const wrappedMessageLines = this.wrapPrefixLine(
            `${EXPLORER_GIT_ACTION_MESSAGE_PREFIX}${message}`,
            Math.max(1, innerWidth - EXPLORER_GIT_ACTION_MESSAGE_INDENT.length),
        );

        return wrappedMessageLines.map(line => ({
            line: `${EXPLORER_GIT_ACTION_MESSAGE_INDENT}${line}`,
            selectableIndex: null,
        }));
    }

    private renderGitActionLabel(action: ExplorerGitAction): string {
        if (action.id !== 'staged-files') {
            return action.label;
        }

        const prefix = this.stagedFilesExpanded
            ? EXPLORER_GIT_STAGED_FILES_EXPANDED_PREFIX
            : EXPLORER_GIT_STAGED_FILES_COLLAPSED_PREFIX;
        return `${prefix}${action.label}`;
    }

    private toggleStagedFileSelection(filePath: string): void {
        if (this.selectedStagedFiles.has(filePath)) {
            this.selectedStagedFiles.delete(filePath);
            return;
        }

        this.selectedStagedFiles.add(filePath);
    }

    private selectGitAction(actionId: ExplorerGitActionId): void {
        const selectableIndex = this.currentSelectableEntries().findIndex(entry => entry.kind === 'action' && entry.actionId === actionId);
        if (selectableIndex >= 0) {
            this.selected = selectableIndex;
        }
    }

    private async refreshGitActionState(): Promise<void> {
        if (!this.hasGitActionSection()) {
            this.stagedFiles = [];
            this.stagedFilesExpanded = false;
            this.selectedStagedFiles.clear();
            return;
        }

        const repoRoot = await this.service.resolveGitRepoRoot(this.currentWorkspaceRoot());
        if (!repoRoot) {
            this.stagedFiles = [];
            this.stagedFilesExpanded = false;
            this.selectedStagedFiles.clear();
            return;
        }

        this.stagedFiles = await this.gitActionRunner.getStagedFiles(repoRoot);
        if (this.stagedFiles.length === 0) {
            this.stagedFilesExpanded = false;
        }

        this.selectedStagedFiles = new Set(
            [...this.selectedStagedFiles].filter(filePath => this.stagedFiles.includes(filePath)),
        );
    }

    private async buildExternalItems(): Promise<ExplorerEntry[]> {
        const items: ExplorerEntry[] = [];

        for (let index = 0; index < this.externalEntries.length; index++) {
            const entry = this.externalEntries[index];
            const rootItem: ExplorerEntry = {
                path: entry.path,
                isDir: entry.isDir,
                depth: 0,
                rootIndex: index,
                scope: 'external',
                externalRootPath: entry.isDir ? entry.path : undefined,
            };

            items.push(rootItem);

            if (!entry.isDir || !this.expanded.has(entry.path)) {
                continue;
            }

            const childItems = await this.service.scanDirectoryContents(entry.path, 1, index, this.expanded);
            items.push(...childItems.map(item => ({
                ...item,
                scope: 'external' as const,
                externalRootPath: entry.path,
            })));
        }

        return items;
    }

    private async confirmExternalFileSelection(): Promise<SidebarCommand[]> {
        const item = this.selectedItem();
        if (!item || item.isDir) {
            return [{ type: SidebarCommandType.SetError, payload: EXPLORER_OPEN_FILE_ERROR }];
        }

        const liveWorkspaceState = this.captureLiveWorkspaceState();
        this.addExternalEntry(item.path, false);
        await this.exitExternalPickerMode(false);
        this.restoreLiveWorkspaceState(liveWorkspaceState);
        this.suppressNextSelectEvent = true;
        await this.scheduleRefresh();
        this.log(`opened external ${EXPLORER_FILE_LABEL} ${item.path}`);
        return this.buildOpenFileCommand(item.path, OPEN_FILE_FOCUS, OPEN_FILE_ADD_TO_OPEN_EDITORS);
    }

    private async confirmExternalFolderSelection(): Promise<SidebarCommand[]> {
        const item = this.selectedItem();
        if (!item?.isDir) {
            return [{ type: SidebarCommandType.SetError, payload: EXPLORER_OPEN_DIRECTORY_ERROR }];
        }

        const liveWorkspaceState = this.captureLiveWorkspaceState();
        this.addExternalEntry(item.path, true);
        await this.exitExternalPickerMode(false);
        this.restoreLiveWorkspaceState(liveWorkspaceState);
        this.expanded.add(item.path);
        this.suppressNextSelectEvent = true;
        await this.scheduleRefresh();
        this.log(`added external ${EXPLORER_DIRECTORY_LABEL} ${item.path}`);
        return [];
    }

    private captureLiveWorkspaceState(): ExplorerWorkspaceSnapshot {
        if (this.workspaceSnapshot) {
            return {
                roots: [...this.workspaceSnapshot.roots],
                expanded: [...this.workspaceSnapshot.expanded],
                selected: this.workspaceSnapshot.selected,
            };
        }

        return {
            roots: [...this.roots],
            expanded: Array.from(this.expanded),
            selected: this.selected,
        };
    }

    private restoreLiveWorkspaceState(snapshot: ExplorerWorkspaceSnapshot): void {
        this.roots = [...snapshot.roots];
        this.expanded = new Set(snapshot.expanded);
        this.selected = snapshot.selected;
    }

    private addExternalEntry(targetPath: string, isDir: boolean): void {
        const alreadyTracked = this.externalEntries.some(entry => entry.path === targetPath && entry.isDir === isDir);
        if (alreadyTracked) {
            return;
        }

        this.externalEntries = [...this.externalEntries, { path: targetPath, isDir }];
    }

    private selectExternalEntry(targetPath: string, isDir: boolean): void {
        const externalIndex = this.items.findIndex(item => item.path === targetPath && item.isDir === isDir && item.scope === 'external' && item.depth === 0);
        if (externalIndex >= 0) {
            this.selected = externalIndex;
        }
    }

    private async handleExternalNavigateLeft(item: ExplorerEntry): Promise<SidebarCommand[]> {
        const parentPath = item.depth > 0
            ? path.dirname(item.path)
            : item.externalRootPath ?? item.path;

        if (item.depth > 0 || (item.externalRootPath && item.path !== item.externalRootPath)) {
            const parentIndex = this.items.findIndex(candidate => candidate.path === parentPath && candidate.isDir && candidate.scope === 'external');
            if (parentIndex >= 0) {
                this.selected = parentIndex;
            }
        }

        return [];
    }

    private async unstageSelectedStagedFiles(): Promise<SidebarCommand[]> {
        const repoRoot = await this.service.resolveGitRepoRoot(this.currentWorkspaceRoot());
        if (!repoRoot) {
            this.gitActionMessages['staged-files'] = EXPLORER_GIT_REPOSITORY_ERROR;
            this.selectGitAction('staged-files');
            await this.scheduleRefresh();
            return [];
        }

        const selectedFilePath = this.selectedStagedFilePath();
        const filePaths = this.selectedStagedFiles.size > 0
            ? [...this.selectedStagedFiles]
            : selectedFilePath
                ? [selectedFilePath]
                : [];

        if (filePaths.length === 0) {
            return [];
        }

        try {
            await this.gitActionRunner.unstageFiles(repoRoot, filePaths);
            this.selectedStagedFiles.clear();
            this.gitActionMessages['staged-files'] = EXPLORER_GIT_UNSTAGE_SELECTED_SUCCESS;
            this.selectGitAction('staged-files');
            await this.scheduleRefresh();
            this.log(`${EXPLORER_GIT_UNSTAGE_SELECTED_LOG_PREFIX} ${this.describePath(repoRoot)}: ${filePaths.join(', ')}`);
            return [];
        } catch (error) {
            this.gitActionMessages['staged-files'] = error instanceof Error ? error.message : String(error);
            this.selectGitAction('staged-files');
            await this.scheduleRefresh();
            return [];
        }
    }

    private async executeGitAction(actionId: ExplorerGitActionId, config: Config): Promise<SidebarCommand[]> {
        const repoRoot = await this.service.resolveGitRepoRoot(this.currentWorkspaceRoot());
        if (!repoRoot) {
            this.gitActionMessages[actionId] = EXPLORER_GIT_REPOSITORY_ERROR;
            await this.scheduleRefresh();
            return [];
        }

        try {
            switch (actionId) {
                case 'stage-all':
                    await this.gitActionRunner.stageAll(repoRoot);
                    this.gitActionMessages[actionId] = EXPLORER_GIT_STAGE_ALL_SUCCESS;
                    await this.scheduleRefresh();
                    this.log(`${EXPLORER_GIT_STAGE_ALL_LOG_PREFIX} ${this.describePath(repoRoot)}`);
                    return [];
                case 'stage-all-tracked':
                    await this.gitActionRunner.stageAllTracked(repoRoot);
                    this.gitActionMessages[actionId] = EXPLORER_GIT_STAGE_ALL_TRACKED_SUCCESS;
                    await this.scheduleRefresh();
                    this.log(`${EXPLORER_GIT_STAGE_ALL_TRACKED_LOG_PREFIX} ${this.describePath(repoRoot)}`);
                    return [];
                case 'stage-all-and-commit': {
                    const commitMessage = await this.gitActionRunner.stageAllAndCommit(repoRoot, config);
                    this.gitActionMessages[actionId] = commitMessage;
                    await this.scheduleRefresh();
                    this.log(`${EXPLORER_GIT_STAGE_ALL_AND_COMMIT_LOG_PREFIX} ${this.describePath(repoRoot)}: ${commitMessage}`);
                    return [];
                }
                case 'stage-all-tracked-and-commit': {
                    const commitMessage = await this.gitActionRunner.stageAllTrackedAndCommit(repoRoot, config);
                    this.gitActionMessages[actionId] = commitMessage;
                    await this.scheduleRefresh();
                    this.log(`${EXPLORER_GIT_STAGE_ALL_TRACKED_AND_COMMIT_LOG_PREFIX} ${this.describePath(repoRoot)}: ${commitMessage}`);
                    return [];
                }
                case 'commit-staged': {
                    const commitMessage = await this.gitActionRunner.commitStaged(repoRoot, config);
                    this.gitActionMessages[actionId] = commitMessage;
                    await this.scheduleRefresh();
                    this.log(`${EXPLORER_GIT_COMMIT_STAGED_LOG_PREFIX} ${this.describePath(repoRoot)}: ${commitMessage}`);
                    return [];
                }
                case 'unstage-all':
                    await this.gitActionRunner.unstageAll(repoRoot);
                    this.selectedStagedFiles.clear();
                    this.gitActionMessages[actionId] = EXPLORER_GIT_UNSTAGE_ALL_SUCCESS;
                    await this.scheduleRefresh();
                    this.log(`${EXPLORER_GIT_UNSTAGE_ALL_LOG_PREFIX} ${this.describePath(repoRoot)}`);
                    return [];
                case 'revert-all-unstaged':
                    await this.gitActionRunner.revertAllUnstaged(repoRoot);
                    this.gitActionMessages[actionId] = EXPLORER_GIT_REVERT_ALL_UNSTAGED_SUCCESS;
                    await this.scheduleRefresh();
                    this.log(`${EXPLORER_GIT_REVERT_ALL_UNSTAGED_LOG_PREFIX} ${this.describePath(repoRoot)}`);
                    return [];
                case 'staged-files':
                    return [];
                default:
                    return [];
            }
        } catch (error) {
            this.gitActionMessages[actionId] = error instanceof Error ? error.message : String(error);
            await this.scheduleRefresh();
            return [];
        }
    }
}
