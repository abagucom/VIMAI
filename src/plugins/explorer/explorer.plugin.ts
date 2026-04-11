import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import { ExplorerService } from './explorer.service.js';
import { ExplorerViewBuilder } from './view-builder.js';
import { ExplorerEntry } from './explorer.types.js';
import * as constants from './explorer.constants.js';
import * as path from 'path';

const OPEN_FILE_FOCUS = true;
const OPEN_FILE_ADD_TO_OPEN_EDITORS = true;
const PREVIEW_FILE_FOCUS = false;
const PREVIEW_FILE_ADD_TO_OPEN_EDITORS = false;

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

    constructor(cwd: string) {
        this.service = new ExplorerService();
        this.roots = [cwd];
        this.refresh();
    }

    commandLabel() { return 'explorer'; }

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
        if (this.createMode) {
            if (key.name === 'escape') {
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
            if (ch === 'f') {
                this.createMode = 'file';
                this.prefixPending = false;
            } else if (ch === 'd') {
                this.createMode = 'dir';
                this.prefixPending = false;
            } else if (key.name === 'escape') {
                this.prefixPending = false;
            }
            return [];
        }

        switch (key.name) {
            case 'n':
                this.prefixPending = true;
                break;
            case 'j':
                return this.moveSelection(1);
            case 'down':
                if (this.selected === this.items.length - 1) {
                    return this.moveSelection(1);
                }
                break;
            case 'k':
                return this.moveSelection(-1);
            case 'up':
                if (this.selected === 0) {
                    return this.moveSelection(-1);
                }
                break;
            case 'h':
            case 'left':
            case 'escape':
            case 'backspace':
                return this.handleNavigateLeft();
            case 'l':
            case 'right':
                return this.handleRight();
            case 'enter':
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

        await this.service.createEntry(baseDir, this.createName, this.createMode === 'dir');
        this.createMode = null;
        this.createName = '';
        await this.refresh();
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
        await this.refresh();

        return [{ type: SidebarCommandType.SetWorkspacePath, payload: parentPath }];
    }

    private async handleNavigateLeft(): Promise<SidebarCommand[]> {
        const item = this.items[this.selected];
        if (item?.isDir && this.expanded.has(item.path)) {
            this.expanded.delete(item.path);
            await this.refresh();
            return [];
        }

        return this.showParentFolder();
    }

    private async handleRight(): Promise<SidebarCommand[]> {
        const item = this.items[this.selected];
        if (!item) return [];
        if (item.isDir) {
            if (!this.expanded.has(item.path)) {
                this.expanded.add(item.path);
                await this.refresh();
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
            await this.refresh();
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
        this.refresh();
    }

    onRootsChanged(roots: string[]): void {
        if (roots.length === 0) {
            return;
        }

        this.roots = [...roots];
        this.expanded.clear();
        this.selected = 0;
        void this.refresh();
    }

    persistState(): any {
        return {
            expanded: Array.from(this.expanded),
            roots: this.roots,
            selected: this.selected
        };
    }
}
