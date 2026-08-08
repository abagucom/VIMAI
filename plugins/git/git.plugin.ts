import { BuiltinPluginContext, formatLogPath, pluginLog, RunCommandPayload, SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../src/core/plugins.js';
import { Config } from '../../src/core/config.js';
import { Rect } from '../../src/core/layout.js';
import path from 'path';
import { GitService } from './git.service.js';
import { GitViewBuilder } from './view-builder.js';
import { GitItem, GitItemType, GitPromptMode } from './git.types.js';
import { GitKeyboardController } from './keyboard.controller.js';
import { GitActions } from './git.actions.js';
import * as constants from './git.constants.js';

const GIT_BRANCH_SEARCH_PROMPT = 'branch search>';
const GIT_PULL_COMMAND = 'git pull --ff-only';
const GIT_FETCH_AND_MERGE_COMMAND = "git fetch && ((git show-ref --verify --quiet refs/remotes/origin/main && git merge --ff-only origin/main) || (git show-ref --verify --quiet refs/remotes/origin/master && git merge --ff-only origin/master) || { echo 'No origin/main or origin/master branch available'; false; })";
const GIT_COMMIT_PROMPT_COMMAND = "printf 'commit message> '; IFS= read -r message && [ -n \"$message\" ] && git commit -m \"$message\"";
const GIT_COMMIT_ALL_MODIFIED_PROMPT_COMMAND = "printf 'commit message> '; IFS= read -r message && [ -n \"$message\" ] && git commit -am \"$message\"";
const GIT_COMMIT_ALL_PROMPT_COMMAND = "printf 'commit message> '; IFS= read -r message && [ -n \"$message\" ] && git add . && git commit -m \"$message\"";
const GIT_NEW_BRANCH_PROMPT_COMMAND = "printf 'new branch> '; IFS= read -r branch && [ -n \"$branch\" ] && git checkout -b \"$branch\"";
const GIT_CLONE_PROMPT_COMMAND = "printf 'repository> '; IFS= read -r repo && [ -n \"$repo\" ] && { printf 'target dir (optional)> '; IFS= read -r dir; if [ -n \"$dir\" ]; then git clone \"$repo\" \"$dir\"; else git clone \"$repo\"; fi; }";
const GIT_CLONE_RECURSIVE_PROMPT_COMMAND = "printf 'repository> '; IFS= read -r repo && [ -n \"$repo\" ] && { printf 'target dir (optional)> '; IFS= read -r dir; if [ -n \"$dir\" ]; then git clone --recursive \"$repo\" \"$dir\"; else git clone --recursive \"$repo\"; fi; }";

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
            case 'search_branches':
                return GIT_BRANCH_SEARCH_PROMPT;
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

    private runInTerminal(command: string): SidebarCommand[] {
        const payload: RunCommandPayload = {
            command,
            cwd: this.cwd,
            focus: true,
        };

        return [{ type: SidebarCommandType.RunCommand, payload }];
    }

    private promptActionCommand(action: 'commit' | 'commit_all_modified' | 'commit_all' | 'new_branch' | 'clone' | 'clone_recursive'): string {
        switch (action) {
            case 'commit':
                return GIT_COMMIT_PROMPT_COMMAND;
            case 'commit_all_modified':
                return GIT_COMMIT_ALL_MODIFIED_PROMPT_COMMAND;
            case 'commit_all':
                return GIT_COMMIT_ALL_PROMPT_COMMAND;
            case 'new_branch':
                return GIT_NEW_BRANCH_PROMPT_COMMAND;
            case 'clone':
                return GIT_CLONE_PROMPT_COMMAND;
            case 'clone_recursive':
                return GIT_CLONE_RECURSIVE_PROMPT_COMMAND;
        }
    }

    private actionCommand(action: string): string | null {
        switch (action) {
            case 'fetch':
                return 'git fetch';
            case 'stage_all':
                return 'git add .';
            case 'stage_all_tracked':
                return 'git add -u';
            case 'unstage_all':
                return 'git reset HEAD';
            case 'push':
                return 'git push';
            case 'pull':
                return GIT_PULL_COMMAND;
            case 'commit':
                return this.promptActionCommand('commit');
            case 'commit_all_modified':
                return this.promptActionCommand('commit_all_modified');
            case 'commit_all':
                return this.promptActionCommand('commit_all');
            case 'undo_last_commit':
                return 'git reset --soft HEAD~1';
            case 'undo_last_commit_unstage_all':
                return 'git reset --mixed HEAD~1';
            case 'undo_last_commit_hard':
                return 'git reset --hard HEAD~1';
            case 'revert_to_last_commit':
                return 'git reset --hard HEAD && git clean -fd';
            case 'fetch_and_merge_main_or_master':
                return GIT_FETCH_AND_MERGE_COMMAND;
            case 'new_branch':
                return this.promptActionCommand('new_branch');
            case 'clone':
                return this.promptActionCommand('clone');
            case 'clone_recursive':
                return this.promptActionCommand('clone_recursive');
            default:
                return null;
        }
    }

    private async executeAction(action: string): Promise<SidebarCommand[]> {
        const terminalCommand = this.actionCommand(action);
        if (terminalCommand) {
            return this.runInTerminal(terminalCommand);
        }

        return GitActions.execute(action, this.service, () => this.refresh());
    }

    private async submitPrompt(): Promise<SidebarCommand[]> {
        const mode = this.promptMode;

        if (!mode) {
            return [];
        }

        this.clearPromptMode();
        await this.rebuildItems();
        return [];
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

    onActivated(): SidebarCommand[] {
        void this.scheduleRefresh();
        return [];
    }

    private async resolveFocusCommand(commands: SidebarCommand[]): Promise<SidebarCommand[]> {
        const focusCommand = commands.find(command => command.type === 'FocusTarget');
        if (focusCommand?.payload === 'open_branch_search_prompt') {
            await this.setPromptMode('search_branches');
            return [];
        }

        switch (focusCommand?.payload) {
            case 'open_commit_prompt':
                return this.runInTerminal(this.promptActionCommand('commit'));
            case 'open_commit_all_modified_prompt':
                return this.runInTerminal(this.promptActionCommand('commit_all_modified'));
            case 'open_commit_all_prompt':
                return this.runInTerminal(this.promptActionCommand('commit_all'));
            case 'open_branch_prompt':
                return this.runInTerminal(this.promptActionCommand('new_branch'));
            case 'open_clone_prompt':
                return this.runInTerminal(this.promptActionCommand('clone'));
            case 'open_clone_recursive_prompt':
                return this.runInTerminal(this.promptActionCommand('clone_recursive'));
            default:
                return commands;
        }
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
            action => this.executeAction(action),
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
                    action => this.executeAction(action)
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
