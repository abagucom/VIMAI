import { BuiltinPluginContext, formatLogPath, pluginLog, SidebarPlugin, SidebarCommand } from '../../src/core/plugins.js';
import { Config } from '../../src/core/config.js';
import { Rect } from '../../src/core/layout.js';
import path from 'path';
import { GitService } from './git.service.js';
import { GitViewBuilder } from './view-builder.js';
import { GitItem, GitItemType, GitPromptMode } from './git.types.js';
import { GitKeyboardController } from './keyboard.controller.js';
import { GitActions } from './git.actions.js';
import * as constants from './git.constants.js';

const GIT_COMMIT_PROMPT = 'commit message>';
const GIT_COMMIT_ALL_MODIFIED_PROMPT = 'stage & commit (tracked)>';
const GIT_COMMIT_ALL_PROMPT = 'add, stage & commit (all)>';
const GIT_BRANCH_PROMPT = 'new branch>';
const GIT_BRANCH_SEARCH_PROMPT = 'branch search>';
const GIT_CLONE_PROMPT = 'clone target>';
const GIT_CLONE_RECURSIVE_PROMPT = 'clone recursive target>';
const GIT_CLONE_USAGE_MESSAGE = 'usage: <repository> [target_dir]';
const GIT_BRANCH_NAME_REQUIRED = 'branch name is required';
const GIT_COMMIT_MESSAGE_REQUIRED = 'commit message is required';
const GIT_CLONE_SUCCESS_MESSAGE = 'Cloned repository';
const GIT_BRANCH_CREATE_SUCCESS_MESSAGE = 'Created branch';
const GIT_COMMIT_SUCCESS_MESSAGE = 'Created commit';
const GIT_COMMIT_ALL_MODIFIED_SUCCESS_MESSAGE = 'Committed tracked changes';
const GIT_COMMIT_ALL_SUCCESS_MESSAGE = 'Committed all changes';

export const pluginId = constants.GIT_SIDEBAR_PLUGIN_ID;
export const pluginOrder = 40;

export function createBuiltinPlugin(context: BuiltinPluginContext): GitPlugin {
    return new GitPlugin(context.workspaceRoot);
}

export class GitPlugin implements SidebarPlugin {
    id = pluginId;
    label = constants.GIT_TITLE;
    private service: GitService;
    private items: GitItem[] = [];
    private selected: number = 0;
    private bStatus: any = null; // using bStatus to avoid conflicting with existing property if any
    private currentBranch: string = '';
    private diffPreview: string[] = [];
    private branchSearchQuery: string = '';
    private promptMode: GitPromptMode | null = null;
    private promptValue: string = '';
    private hasRepository: boolean = false;
    private cwd: string;
    private diffPreviewVisible: boolean = false;
    private refreshPromise: Promise<void> = Promise.resolve();

    constructor(cwd: string) {
        this.cwd = cwd;
        this.service = new GitService(cwd);
        void this.scheduleRefresh();
    }

    commandLabel() { return 'git'; }

    private log(message: string): void {
        pluginLog(this.id, message);
    }

    private describePath(targetPath: string): string {
        return formatLogPath(this.cwd || process.cwd(), targetPath);
    }

    waitUntilReady(): Promise<void> {
        return this.refreshPromise;
    }

    async refresh() {
        try {
            const branches = await this.service.getBranches();
            this.bStatus = await this.service.getStatus();
            this.currentBranch = branches.current ?? '';
            this.hasRepository = true;
            await this.rebuildItems();
        } catch (e) {
            this.bStatus = null;
            this.currentBranch = '';
            this.hasRepository = false;
            this.items = GitViewBuilder.buildNoRepositoryItems();
        }
    }

    private async updateDiffPreview() {
        if (!this.diffPreviewVisible) {
            this.diffPreview = [];
            return;
        }

        const item = this.items[this.selected];
        if (item && item.type === GitItemType.File) {
            try {
                const diff = await this.service.getDiff(item.label, !!item.staged);
                this.diffPreview = diff.split('\n').filter(l => l.trim()).slice(0, 30);
            } catch {
                this.diffPreview = [];
            }
        } else {
            this.diffPreview = [];
        }
    }

    private async rebuildItems() {
        if (!this.hasRepository) {
            this.items = GitViewBuilder.buildNoRepositoryItems();
            return;
        }

        const branches = await this.service.getBranches();
        const remoteSummary = GitService.formatRemoteSummary(this.bStatus?.ahead || 0, this.bStatus?.behind || 0);
        this.items = GitViewBuilder.buildItems(this.bStatus, branches, this.currentBranch, this.branchSearchQuery, remoteSummary);
    }

    private promptPrefix(): string {
        switch (this.promptMode) {
            case 'commit':
                return GIT_COMMIT_PROMPT;
            case 'commit_all_modified':
                return GIT_COMMIT_ALL_MODIFIED_PROMPT;
            case 'commit_all':
                return GIT_COMMIT_ALL_PROMPT;
            case 'new_branch':
                return GIT_BRANCH_PROMPT;
            case 'search_branches':
                return GIT_BRANCH_SEARCH_PROMPT;
            case 'clone':
                return GIT_CLONE_PROMPT;
            case 'clone_recursive':
                return GIT_CLONE_RECURSIVE_PROMPT;
            default:
                return '';
        }
    }

    private async setPromptMode(mode: GitPromptMode): Promise<void> {
        this.promptMode = mode;
        this.promptValue = '';
        if (mode === 'search_branches') {
            this.branchSearchQuery = '';
            await this.rebuildItems();
            this.selected = 0;
        }
    }

    private clearPromptMode(): void {
        this.promptMode = null;
        this.promptValue = '';
        this.branchSearchQuery = '';
    }

    private parseCloneInput(value: string): { repository: string; directory?: string } | null {
        const trimmed = value.trim();
        if (!trimmed) {
            return null;
        }

        const [repository, directory] = trimmed.split(/\s+/, 2);
        if (!repository) {
            return null;
        }

        return { repository, directory };
    }

    private async submitPrompt(): Promise<SidebarCommand[]> {
        const value = this.promptValue.trim();
        const mode = this.promptMode;

        if (!mode) {
            return [];
        }

        if (mode === 'search_branches') {
            this.clearPromptMode();
            await this.rebuildItems();
            return [];
        }

        if ((mode === 'commit' || mode === 'commit_all_modified' || mode === 'commit_all') && !value) {
            return [{ type: 'SetError' as any, payload: GIT_COMMIT_MESSAGE_REQUIRED }];
        }

        if (mode === 'new_branch' && !value) {
            return [{ type: 'SetError' as any, payload: GIT_BRANCH_NAME_REQUIRED }];
        }

        if ((mode === 'clone' || mode === 'clone_recursive') && !this.parseCloneInput(value)) {
            return [{ type: 'SetError' as any, payload: GIT_CLONE_USAGE_MESSAGE }];
        }

        try {
            switch (mode) {
                case 'commit':
                    await this.service.commit(value);
                    this.clearPromptMode();
                    await this.refresh();
                    return [{ type: 'SetStatus' as any, payload: GIT_COMMIT_SUCCESS_MESSAGE }];
                case 'commit_all_modified':
                    await this.service.commitAllModified(value);
                    this.clearPromptMode();
                    await this.refresh();
                    return [{ type: 'SetStatus' as any, payload: GIT_COMMIT_ALL_MODIFIED_SUCCESS_MESSAGE }];
                case 'commit_all':
                    await this.service.commitAll(value);
                    this.clearPromptMode();
                    await this.refresh();
                    return [{ type: 'SetStatus' as any, payload: GIT_COMMIT_ALL_SUCCESS_MESSAGE }];
                case 'new_branch':
                    await this.service.createBranch(value);
                    this.clearPromptMode();
                    await this.refresh();
                    return [{ type: 'SetStatus' as any, payload: `${GIT_BRANCH_CREATE_SUCCESS_MESSAGE}: ${value}` }];
                case 'clone':
                case 'clone_recursive': {
                    const cloneTarget = this.parseCloneInput(value);
                    if (!cloneTarget) {
                        return [{ type: 'SetError' as any, payload: GIT_CLONE_USAGE_MESSAGE }];
                    }
                    await this.service.clone(cloneTarget.repository, cloneTarget.directory, mode === 'clone_recursive');
                    this.clearPromptMode();
                    await this.refresh();
                    return [{ type: 'SetStatus' as any, payload: GIT_CLONE_SUCCESS_MESSAGE }];
                }
                default:
                    return [];
            }
        } catch (error) {
            return [{ type: 'SetError' as any, payload: String(error) }];
        }
    }

    private openSelectedFile(): SidebarCommand[] {
        const item = this.items[this.selected];
        if (!item || item.type !== GitItemType.File) {
            return [];
        }

        return [{
            type: 'OpenFile' as any,
            payload: {
                path: path.join(this.cwd, item.label),
                focus: true,
                add_to_open_editors: true,
            },
        }];
    }

    private async toggleDiffPreview(): Promise<void> {
        const item = this.items[this.selected];
        if (!item || item.type !== GitItemType.File) {
            this.diffPreviewVisible = false;
            this.diffPreview = [];
            return;
        }

        this.diffPreviewVisible = !this.diffPreviewVisible;
        await this.updateDiffPreview();
        this.log(`${this.diffPreviewVisible ? 'opened' : 'closed'} diff preview for ${item.label}`);
    }

    renderLines(innerWidth: number): string[] {
        let lines = GitViewBuilder.renderLines(this.items, this.selected, this.diffPreview);
        if (this.promptMode) {
            lines.unshift(`{blue-fg}${this.promptPrefix()}{/blue-fg} ${this.promptValue}_`);
        }
        return lines;
    }

    private async resolveFocusCommand(commands: SidebarCommand[]): Promise<SidebarCommand[]> {
        const focusCommand = commands.find(command => command.type === 'FocusTarget');
        if (focusCommand?.payload === 'open_commit_prompt') {
            await this.setPromptMode('commit');
            return [];
        }
        if (focusCommand?.payload === 'open_commit_all_modified_prompt') {
            await this.setPromptMode('commit_all_modified');
            return [];
        }
        if (focusCommand?.payload === 'open_commit_all_prompt') {
            await this.setPromptMode('commit_all');
            return [];
        }
        if (focusCommand?.payload === 'open_branch_prompt') {
            await this.setPromptMode('new_branch');
            return [];
        }
        if (focusCommand?.payload === 'open_branch_search_prompt') {
            await this.setPromptMode('search_branches');
            return [];
        }
        if (focusCommand?.payload === 'open_clone_prompt') {
            await this.setPromptMode('clone');
            return [];
        }
        if (focusCommand?.payload === 'open_clone_recursive_prompt') {
            await this.setPromptMode('clone_recursive');
            return [];
        }

        return commands;
    }

    async handleSelect(index: number): Promise<SidebarCommand[]> {
        if (this.promptMode || index < 0 || index >= this.items.length) {
            return [];
        }

        const prevSelected = this.selected;
        this.selected = index;
        if (this.selected !== prevSelected && this.diffPreviewVisible) {
            await this.updateDiffPreview();
        }

        const commands = await GitActions.handleItemSelect(
            this.items[this.selected],
            this.service,
            () => this.refresh(),
            action => GitActions.execute(action, this.service, () => this.refresh()),
        );

        return this.resolveFocusCommand(commands);
    }

    async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        if (this.promptMode) {
            if (key.name === 'escape') {
                this.clearPromptMode();
                await this.rebuildItems();
            } else if (key.name === 'enter') {
                return this.submitPrompt();
            } else if (key.name === 'backspace') {
                this.promptValue = this.promptValue.slice(0, -1);
                if (this.promptMode === 'search_branches') {
                    this.branchSearchQuery = this.promptValue;
                    await this.rebuildItems();
                }
            } else if (ch && ch.length === 1) {
                this.promptValue += ch;
                if (this.promptMode === 'search_branches') {
                    this.branchSearchQuery = this.promptValue;
                    await this.rebuildItems();
                }
            }
            return [];
        }

        if (key.name === 'right' || ch === 'o') {
            return this.openSelectedFile();
        }

        if (ch === 'd') {
            await this.toggleDiffPreview();
            return [];
        }

        if (ch === '/') {
            await this.setPromptMode('search_branches');
            return [];
        }

        const prevSelected = this.selected;
        const result = GitKeyboardController.handle(
            ch,
            key,
            { selected: this.selected, totalItems: this.items.length },
            {
                handleSelect: () => GitActions.handleItemSelect(
                    this.items[this.selected],
                    this.service,
                    () => this.refresh(),
                    (action) => GitActions.execute(action, this.service, () => this.refresh())
                ),
                refresh: () => this.refresh()
            }
        );

        this.selected = result.selected;
        if (this.selected !== prevSelected && this.diffPreviewVisible) {
            await this.updateDiffPreview();
        }

        const commands = await result.commands;
        return this.resolveFocusCommand(commands);
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
        this.cwd = cwd;
        this.service = new GitService(cwd);
        if (state && state.selected !== undefined) {
            this.selected = state.selected;
        }
        void this.scheduleRefresh();
    }

    onRootsChanged(roots: string[]): void {
        if (roots.length === 0) {
            return;
        }

        this.cwd = roots[0];
        this.service = new GitService(roots[0]);
        void this.scheduleRefresh();
        this.log(`changed repository root to ${this.describePath(roots[0])}`);
    }

    persistState(): any { return { selected: this.selected }; }

    private scheduleRefresh(): Promise<void> {
        this.refreshPromise = this.refresh();
        return this.refreshPromise;
    }
}
