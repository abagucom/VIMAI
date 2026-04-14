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
import { ExplorerService } from './explorer.service.js';
import { ExplorerViewBuilder } from './view-builder.js';
import { ExplorerEntry } from './explorer.types.js';
import * as constants from './explorer.constants.js';
import * as path from 'path';
import { InputDispatcher } from '../../src/app/input-dispatch.js';
import { WORKSPACE_SHORTCUT_EXTENSION } from '../../src/core/workspace-shortcut.js';

const OPEN_FILE_FOCUS = true;
const OPEN_FILE_ADD_TO_OPEN_EDITORS = true;
const PREVIEW_FILE_FOCUS = false;
const PREVIEW_FILE_ADD_TO_OPEN_EDITORS = false;
const EXPLORER_DIRECTORY_LABEL = 'directory';
const EXPLORER_FILE_LABEL = 'file';
const WORKSPACE_FILE_LABEL = 'workspace file';
const WORKSPACE_OPEN_PROMPT = `open workspace> select a ${WORKSPACE_SHORTCUT_EXTENSION} file and press Enter`;
const WORKSPACE_SAVE_PROMPT = 'save workspace>';
const WORKSPACE_SAVE_LOCATION_PREFIX = 'location>';
const WORKSPACE_EMPTY_NAME_ERROR = 'Workspace file name cannot be empty';
const WORKSPACE_SLASH_ERROR = 'Workspace file name cannot contain slashes';
const WORKSPACE_SELECTION_ERROR = `Select a ${WORKSPACE_SHORTCUT_EXTENSION} file.`;
const EXPLORER_OPEN_ACTION_PROMPT = 'open> f:file | d:folder | w:workspace | Esc:cancel';
const EXPLORER_OPEN_FILE_ERROR = 'Select a file to open.';
const EXPLORER_OPEN_DIRECTORY_ERROR = 'Select a folder to open.';
const EXPLORER_HEADER_DIVIDER_CHARACTER = '─';
const WORKSPACE_SAVED_NOTICE_PREFIX = 'saved>';
const WORKSPACE_ERROR_NOTICE_PREFIX = 'error>';
const WRAP_BREAK_CHARACTERS = [' ', '/', '\\', '-', '_'];

type WorkspaceMode = 'open' | 'save';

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
    private selected: number = 0;
    private createMode: 'file' | 'dir' | null = null;
    private createName: string = '';
    private openPending: boolean = false;
    private prefixPending: boolean = false;
    private refreshPromise: Promise<void> = Promise.resolve();
    private workspaceMode: WorkspaceMode | null = null;
    private workspaceSnapshot: ExplorerWorkspaceSnapshot | null = null;
    private workspaceSaveName: string = '';
    private workspaceNotice: string = '';
    private renderedPrefixLineCount: number = 0;
    private suppressNextSelectEvent: boolean = false;

    constructor(cwd: string) {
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
        const scannedItems = await this.service.scanRoots(this.roots, this.expanded);
        this.items = this.filterItemsForMode(scannedItems);
        if (this.selected >= this.items.length) {
            this.selected = Math.max(0, this.items.length - 1);
        }
    }

    renderLines(innerWidth: number): string[] {
        const prefixLines = this.buildPrefixLines(innerWidth);
        this.renderedPrefixLineCount = prefixLines.length;

        return [
            ...prefixLines,
            ...ExplorerViewBuilder.renderLines(this.items, this.selected, this.expanded),
        ];
    }

    selectedIndex(): number | null {
        return this.selected >= 0 && this.selected < this.items.length
            ? this.selected + this.nonItemPrefixLineCount()
            : null;
    }

    async beginWorkspaceShortcutSave(browserRoot: string, defaultFileName: string): Promise<void> {
        await this.enterWorkspaceMode('save', browserRoot, defaultFileName);
    }

    async beginWorkspaceShortcutOpen(browserRoot: string): Promise<void> {
        await this.enterWorkspaceMode('open', browserRoot, '');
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

    async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        const shortcuts = config.explorer.shortcuts;

        if (this.workspaceMode === 'save') {
            return this.handleWorkspaceSaveKey(ch, key, shortcuts);
        }

        if (this.workspaceMode === 'open') {
            return this.handleWorkspaceOpenKey(key, shortcuts);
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
            this.prefixPending = true;
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open_prefix)) {
            this.prefixPending = false;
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

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open)) {
            return this.handleRight();
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_select)) {
            return this.handleSelectedItem();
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
            return this.openSelectedFile();
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open_dir)) {
            this.openPending = false;
            return this.openSelectedDirectory();
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_open_workspace)) {
            this.openPending = false;
            return [{ type: SidebarCommandType.OpenWorkspacePicker }];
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
        const item = this.items[this.selected];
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
        const item = this.items[this.selected];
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
        const item = this.items[this.selected];
        if (!item) {
            return [];
        }

        if (item.isDir) {
            await this.expandSelectedDirectoryLocally();
            return [];
        }

        return this.openSelectedWorkspaceFile();
    }

    private openSelectedWorkspaceFile(): SidebarCommand[] {
        const item = this.items[this.selected];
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

        this.roots = [parentPath];
        this.expanded.clear();
        this.selected = 0;
        await this.scheduleRefresh();

        return [{ type: SidebarCommandType.SetWorkspacePath, payload: parentPath }];
    }

    private async handleNavigateLeft(): Promise<SidebarCommand[]> {
        const item = this.items[this.selected];
        if (item?.isDir && this.expanded.has(item.path)) {
            this.expanded.delete(item.path);
            await this.scheduleRefresh();
            this.log(`collapsed ${this.describePath(item.path)}`);
            return [];
        }

        return this.showParentFolder();
    }

    private async toggleSelectedDirectory(): Promise<SidebarCommand[]> {
        const item = this.items[this.selected];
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

    private async handleRight(): Promise<SidebarCommand[]> {
        const item = this.items[this.selected];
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

    private openSelectedFile(): SidebarCommand[] | Promise<SidebarCommand[]> {
        const item = this.items[this.selected];
        if (!item || item.isDir) {
            return [{ type: SidebarCommandType.SetError, payload: EXPLORER_OPEN_FILE_ERROR }];
        }

        return this.handleSelectedItem();
    }

    private openSelectedDirectory(): SidebarCommand[] | Promise<SidebarCommand[]> {
        const item = this.items[this.selected];
        if (!item?.isDir) {
            return [{ type: SidebarCommandType.SetError, payload: EXPLORER_OPEN_DIRECTORY_ERROR }];
        }

        return this.handleSelectedItem();
    }

    private async handleSelectedItem(): Promise<SidebarCommand[]> {
        const item = this.items[this.selected];
        if (!item) return [];
        if (item.isDir) {
            this.roots = [item.path];
            this.expanded.clear();
            this.selected = 0;
            await this.scheduleRefresh();
            return [{ type: SidebarCommandType.SetWorkspacePath, payload: item.path }];
        } else {
            return this.buildOpenFileCommand(item.path, OPEN_FILE_FOCUS, OPEN_FILE_ADD_TO_OPEN_EDITORS);
        }
    }

    async handleSelect(index: number): Promise<SidebarCommand[]> {
        if (this.suppressNextSelectEvent) {
            this.suppressNextSelectEvent = false;
            return [];
        }

        const itemIndex = index - this.nonItemPrefixLineCount();

        if (itemIndex < 0 || itemIndex >= this.items.length) {
            return [];
        }

        this.selected = itemIndex;

        if (this.workspaceMode) {
            return [];
        }

        return this.previewSelectedItem();
    }

    private moveSelection(delta: number): SidebarCommand[] {
        if (this.items.length === 0) {
            return [];
        }

        this.selected = (this.selected + delta + this.items.length) % this.items.length;
        return this.previewSelectedItem();
    }

    private previewSelectedItem(): SidebarCommand[] {
        const item = this.items[this.selected];
        if (!item || item.isDir) {
            return [];
        }

        return this.buildOpenFileCommand(item.path, PREVIEW_FILE_FOCUS, PREVIEW_FILE_ADD_TO_OPEN_EDITORS);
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
        this.suppressNextSelectEvent = false;
        if (state) {
            this.expanded = new Set(state.expanded || []);
            this.roots = state.roots || [cwd];
            this.selected = state.selected || 0;
        } else {
            this.roots = [cwd];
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
        this.createMode = null;
        void this.scheduleRefresh().then(() => {
            this.log(`loaded ${this.items.length} entries from ${this.describePath(this.roots[0])}`);
        });
    }

    persistState(): any {
        return {
            expanded: Array.from(this.expanded),
            roots: this.roots,
            selected: this.selected
        };
    }

    private filterItemsForMode(items: ExplorerEntry[]): ExplorerEntry[] {
        if (this.workspaceMode === 'save') {
            return items.filter(item => item.isDir);
        }

        if (this.workspaceMode === 'open') {
            return items.filter(item => item.isDir || this.isWorkspaceFile(item.path));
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

        if (this.workspaceMode === 'open' || this.createMode || this.openPending || this.prefixPending) {
            return workspaceNoticeLineCount + 1;
        }

        return workspaceNoticeLineCount + 2;
    }

    private moveSelectionWithoutPreview(delta: number): void {
        if (this.items.length === 0) {
            return;
        }

        const initialIndex = this.selected < 0
            ? (delta > 0 ? 0 : this.items.length - 1)
            : (this.selected + delta + this.items.length) % this.items.length;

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
        this.roots = [browserRoot];
        this.expanded.clear();
        this.selected = mode === 'save' ? -1 : 0;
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

    private async navigateLeftLocally(): Promise<void> {
        const item = this.items[this.selected];
        if (item?.isDir && this.expanded.has(item.path)) {
            this.expanded.delete(item.path);
            await this.scheduleRefresh();
            return;
        }

        await this.showParentFolderLocally();
    }

    private async expandSelectedDirectoryLocally(): Promise<void> {
        const item = this.items[this.selected];
        if (!item?.isDir || this.expanded.has(item.path)) {
            return;
        }

        this.expanded.add(item.path);
        await this.scheduleRefresh();
    }

    private async toggleSelectedDirectoryLocally(): Promise<void> {
        const item = this.items[this.selected];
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
        const item = this.items[this.selected];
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
}
