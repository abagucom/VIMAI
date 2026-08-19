import { BuiltinPluginContext, formatLogPath, pluginLog, SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../../src/plugins-core7/plugins.js';
import { Config } from '../../../src/app/app-entry/config.js';

import path from 'path';
import { GitService } from './git.service.js';
import { GitViewBuilder } from '../../aicoder/tools/view/view-builder.js';
import { GitItem, GitItemType, GitPromptMode } from './git.types.js';
import { GitKeyboardController } from '../../aicoder/services/keyboard.controller.js';
import { GitActions } from '../view/git.actions.js';
import * as constants from './git.constants.js';

import {
    GIT_BRANCH_SEARCH_PROMPT,
    GIT_PULL_COMMAND,
    GIT_FETCH_AND_MERGE_COMMAND,
    GIT_COMMIT_PROMPT_COMMAND,
    GIT_COMMIT_ALL_MODIFIED_PROMPT_COMMAND,
    GIT_COMMIT_ALL_PROMPT_COMMAND,
    GIT_NEW_BRANCH_PROMPT_COMMAND,
    GIT_CLONE_PROMPT_COMMAND,
    GIT_CLONE_RECURSIVE_PROMPT_COMMAND,
    pluginId,
    pluginOrder,
} from './git.constants.js';

export { pluginId, pluginOrder };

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
    private log(message: string): void { pluginLog(this.id, message); }
    private describePath(targetPath: string): string { return formatLogPath(this.cwd || process.cwd(), targetPath); }
    waitUntilReady(): Promise<void> { return this.refreshPromise; }

    async refresh() {
        try {
            const branches = await this.service.getBranches();
            this.bStatus = await this.service.getStatus();
            this.currentBranch = branches.current ?? '';
            this.hasRepository = true;
            await this.rebuildItems();
        } catch {
            this.bStatus = null;
            this.currentBranch = '';
            this.hasRepository = false;
            this.items = GitViewBuilder.buildNoRepositoryItems();
        }
    }

    private async updateDiffPreview() {
        if (!this.diffPreviewVisible) { this.diffPreview = []; return; }
        const item = this.items[this.selected];
        if (item && item.type === GitItemType.File) {
            try {
                const diff = await this.service.getDiff(item.label, !!item.staged);
                this.diffPreview = diff.split('\n').filter(l => l.trim()).slice(0, 30);
            } catch { this.diffPreview = []; }
        } else this.diffPreview = [];
    }

    private async rebuildItems() {
        if (!this.hasRepository) { this.items = GitViewBuilder.buildNoRepositoryItems(); return; }
        const branches = await this.service.getBranches();
        const remoteSummary = GitService.formatRemoteSummary(this.bStatus?.ahead || 0, this.bStatus?.behind || 0);
        this.items = GitViewBuilder.buildItems(this.bStatus, branches, this.currentBranch, this.branchSearchQuery, remoteSummary);
    }

    private promptPrefix(): string { return this.promptMode === 'search_branches' ? GIT_BRANCH_SEARCH_PROMPT : ''; }

    private async setPromptMode(mode: GitPromptMode): Promise<void> {
        this.promptMode = mode;
        this.promptValue = '';
        if (mode === 'search_branches') { this.branchSearchQuery = ''; await this.rebuildItems(); this.selected = 0; }
    }

    private clearPromptMode(): void { this.promptMode = null; this.promptValue = ''; this.branchSearchQuery = ''; }

    private runInTerminal(command: string): SidebarCommand[] {
        return [{ type: SidebarCommandType.RunCommand, payload: { command, cwd: this.cwd, focus: true } }];
    }

    private actionCommand(action: string): string | null {
        const commands: Record<string, string> = {
            fetch: 'git fetch', stage_all: 'git add .', stage_all_tracked: 'git add -u', unstage_all: 'git reset HEAD',
            push: 'git push', pull: GIT_PULL_COMMAND, commit: GIT_COMMIT_PROMPT_COMMAND,
            commit_all_modified: GIT_COMMIT_ALL_MODIFIED_PROMPT_COMMAND, commit_all: GIT_COMMIT_ALL_PROMPT_COMMAND,
            undo_last_commit: 'git reset --soft HEAD~1', undo_last_commit_unstage_all: 'git reset --mixed HEAD~1',
            undo_last_commit_hard: 'git reset --hard HEAD~1', revert_to_last_commit: 'git reset --hard HEAD && git clean -fd',
            fetch_and_merge_main_or_master: GIT_FETCH_AND_MERGE_COMMAND, new_branch: GIT_NEW_BRANCH_PROMPT_COMMAND,
            clone: GIT_CLONE_PROMPT_COMMAND, clone_recursive: GIT_CLONE_RECURSIVE_PROMPT_COMMAND,
        };
        return commands[action] ?? null;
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
        const actionMap: Record<string, string> = {
            open_commit_prompt: 'commit',
            open_commit_all_modified_prompt: 'commit_all_modified',
            open_commit_all_prompt: 'commit_all',
            open_branch_prompt: 'new_branch',
            open_clone_prompt: 'clone',
            open_clone_recursive_prompt: 'clone_recursive',
        };
        const action = focusCommand?.payload ? actionMap[focusCommand.payload as string] : undefined;
        return action ? this.runInTerminal(this.actionCommand(action)!) : commands;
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
            } else if (key.name === 'backspace' || (ch && ch.length === 1)) {
                this.promptValue = key.name === 'backspace' ? this.promptValue.slice(0, -1) : this.promptValue + ch;
                if (this.promptMode === 'search_branches') {
                    this.branchSearchQuery = this.promptValue;
                    await this.rebuildItems();
                }
            }
            return [];
        }

        if (key.name === 'right' || ch === 'o') return this.openSelectedFile();
        if (ch === 'd') { await this.toggleDiffPreview(); return []; }
        if (ch === '/') { await this.setPromptMode('search_branches'); return []; }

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

    handleClick(): SidebarCommand[] { return []; }

    restoreState(cwd: string, state: any): void {
        this.cwd = cwd;
        this.service = new GitService(cwd);
        if (state?.selected !== undefined) this.selected = state.selected;
        void this.scheduleRefresh();
    }

    onRootsChanged(roots: string[]): void {
        if (roots.length === 0) return;
        this.cwd = roots[0];
        this.service = new GitService(roots[0]);
        void this.scheduleRefresh();
        this.log(`changed repository root to ${this.describePath(roots[0])}`);
    }

    persistState(): any { return { selected: this.selected }; }
    private scheduleRefresh(): Promise<void> { return (this.refreshPromise = this.refresh()); }
}
