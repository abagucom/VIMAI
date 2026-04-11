import { formatLogPath, pluginLog, SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import { ExplorerService } from './explorer.service.js';
import { ExplorerViewBuilder } from './view-builder.js';
import { ExplorerEntry } from './explorer.types.js';
import * as constants from './explorer.constants.js';
import * as path from 'path';
import { InputDispatcher } from '../../app/input-dispatch.js';

const OPEN_FILE_FOCUS = true;
const OPEN_FILE_ADD_TO_OPEN_EDITORS = true;
const PREVIEW_FILE_FOCUS = false;
const PREVIEW_FILE_ADD_TO_OPEN_EDITORS = false;
const EXPLORER_DIRECTORY_LABEL = 'directory';
const EXPLORER_FILE_LABEL = 'file';

export class ExplorerPlugin implements SidebarPlugin {
    id = constants.EXPLORER_SIDEBAR_PLUGIN_ID;
    label = 'explorer';
    private service: ExplorerService;
    private roots: string[];
    private expanded: Set<string> = new Set();
    private items: ExplorerEntry[] = [];
    private selected: number = 0;
    private createMode: 'file' | 'dir' | null = null;
    private createName: string = '';
    private prefixPending: boolean = false;
    private refreshPromise: Promise<void> = Promise.resolve();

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
        this.items = await this.service.scanRoots(this.roots, this.expanded);
        if (this.selected >= this.items.length) {
            this.selected = Math.max(0, this.items.length - 1);
        }
    }

    renderLines(innerWidth: number): string[] {
        let lines = ExplorerViewBuilder.renderLines(this.items, this.selected, this.expanded);
        if (this.createMode) {
            lines.unshift(`new ${this.createMode}> ${this.createName}_`);
        } else if (this.prefixPending) {
            lines.unshift("new> d:directory | f:file | Esc:cancel");
        }
        return lines;
    }

    selectedIndex(): number {
        return this.selected;
    }

    async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        const shortcuts = config.explorer.shortcuts;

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
            this.prefixPending = true;
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_up)) {
            if (this.usesBuiltInVerticalMovement(key, 'up')) {
                return this.selected === 0 ? this.moveSelection(-1) : [];
            }

            return this.moveSelection(-1);
        }

        if (InputDispatcher.matchesShortcutBindings(key, shortcuts.tree_down)) {
            if (this.usesBuiltInVerticalMovement(key, 'down')) {
                return this.selected === this.items.length - 1 ? this.moveSelection(1) : [];
            }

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
        this.selected = index;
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

    private usesBuiltInVerticalMovement(key: { name?: string; ctrl?: boolean; meta?: boolean; shift?: boolean }, direction: 'up' | 'down'): boolean {
        return key.name === direction && !key.ctrl && !key.meta && !key.shift;
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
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

        this.roots = [...roots];
        this.expanded.clear();
        this.selected = 0;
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

    private scheduleRefresh(): Promise<void> {
        this.refreshPromise = this.refresh();
        return this.refreshPromise;
    }
}
