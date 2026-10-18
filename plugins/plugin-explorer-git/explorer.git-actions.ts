import { FileStatusResult, StatusResult } from 'simple-git';
import { Config } from '../../src/app/app-entry/config.js';
import { GitService } from '../git/core/git.service.js';
import * as constants from '../plugin-explorer/explorer.constants.js';

export interface Message {
    role: 'user' | 'assistant' | 'system';
    content: string;
}

export class AIService {
    constructor(public host: string = 'http://127.0.0.1:11434') {}

    async *chatStream(_model: string, _messages: Message[], _think: boolean = false): AsyncGenerator<{ content?: string }> {
        yield { content: '' };
    }
}

const AI_COMMIT_DEFAULT_HOST = 'http://127.0.0.1:11434';
const AI_COMMIT_EMPTY_MESSAGE_ERROR = 'Failed to generate a commit message.';
const AI_COMMIT_MAX_MESSAGE_LENGTH = 72;
const AI_COMMIT_NO_STAGED_FILES_ERROR = 'No staged files found to commit.';
const AI_COMMIT_NO_WORKING_CHANGES_ERROR = 'No changed files found to stage and commit.';
const AI_COMMIT_QUOTE_PATTERN = /^['"`]+|['"`]+$/g;
const AI_COMMIT_STATUS_SEPARATOR = ' ';
const AI_COMMIT_SYSTEM_PROMPT = 'Return only one git commit message line in imperative mood, no quotes, max 72 characters.';
const AI_COMMIT_TIMEOUT_ERROR = 'Timed out while generating a commit message.';
const AI_COMMIT_TIMEOUT_MULTIPLIER_MS = 1000;
const AI_COMMIT_USER_PROMPT_PREFIX = 'Generate a concise git commit message for these files:';
const AI_COMMIT_USER_SCOPE_ALL = 'all working tree changes';
const AI_COMMIT_USER_SCOPE_PREFIX = 'Commit scope:';
const AI_COMMIT_USER_SCOPE_STAGED = 'currently staged changes';
const AI_COMMIT_USER_SEPARATOR = '\n';
const GIT_NO_CHANGE_STATUS = ' ';
const GIT_RENAME_SEPARATOR = ' -> ';
const GIT_STATUS_PLACEHOLDER = '.';
const GIT_UNTRACKED_STATUS = '?';

export type ExplorerGitActionId = 'stage-all' | 'stage-all-tracked' | 'stage-all-and-commit' | 'stage-all-tracked-and-commit' | 'commit-staged' | 'unstage-all' | 'revert-all-unstaged' | 'staged-files';

export interface ExplorerGitAction {
    id: ExplorerGitActionId;
    label: string;
}

export const EXPLORER_GIT_ACTIONS: readonly ExplorerGitAction[] = [
    { id: 'stage-all', label: constants.EXPLORER_GIT_ACTION_STAGE_ALL_LABEL },
    { id: 'stage-all-tracked', label: constants.EXPLORER_GIT_ACTION_STAGE_ALL_TRACKED_LABEL },
    { id: 'stage-all-and-commit', label: constants.EXPLORER_GIT_ACTION_STAGE_ALL_AND_COMMIT_LABEL },
    { id: 'stage-all-tracked-and-commit', label: constants.EXPLORER_GIT_ACTION_STAGE_ALL_TRACKED_AND_COMMIT_LABEL },
    { id: 'commit-staged', label: constants.EXPLORER_GIT_ACTION_COMMIT_STAGED_LABEL },
    { id: 'unstage-all', label: constants.EXPLORER_GIT_ACTION_UNSTAGE_ALL_LABEL },
    { id: 'revert-all-unstaged', label: constants.EXPLORER_GIT_ACTION_REVERT_ALL_UNSTAGED_LABEL },
    { id: 'staged-files', label: constants.EXPLORER_GIT_ACTION_STAGED_FILES_LABEL },
];

export class ExplorerGitActionRunner {
    private host: string;
    private ollama: AIService;

    constructor(endpoint: string = AI_COMMIT_DEFAULT_HOST) {
        this.host = ExplorerGitActionRunner.resolveHost(endpoint);
        this.ollama = new AIService(this.host);
    }

    async stageAll(repoRoot: string): Promise<void> {
        await new GitService(repoRoot).stageAll();
    }

    async stageAllTracked(repoRoot: string): Promise<void> {
        await new GitService(repoRoot).stageAllTracked();
    }

    async unstageAll(repoRoot: string): Promise<void> {
        await new GitService(repoRoot).unstageAll();
    }

    async revertAllUnstaged(repoRoot: string): Promise<void> {
        await new GitService(repoRoot).discardUnstagedChanges();
    }

    async unstageFiles(repoRoot: string, filePaths: string[]): Promise<void> {
        const gitService = new GitService(repoRoot);

        for (const filePath of filePaths) {
            await gitService.unstageFile(filePath);
        }
    }

    async stageAllAndCommit(repoRoot: string, config: Config): Promise<string> {
        const gitService = new GitService(repoRoot);
        const status = await gitService.getStatus();
        const changedFiles = this.collectChangedFiles(status, false);
        if (changedFiles.length === 0) {
            throw new Error(AI_COMMIT_NO_WORKING_CHANGES_ERROR);
        }

        const commitMessage = await this.generateCommitMessage(changedFiles, config, AI_COMMIT_USER_SCOPE_ALL);
        await gitService.commitAll(commitMessage);
        return commitMessage;
    }

    async stageAllTrackedAndCommit(repoRoot: string, config: Config): Promise<string> {
        const gitService = new GitService(repoRoot);
        const status = await gitService.getStatus();
        const changedFiles = this.collectChangedFiles(status, false, true);
        if (changedFiles.length === 0) {
            throw new Error(AI_COMMIT_NO_WORKING_CHANGES_ERROR);
        }

        const commitMessage = await this.generateCommitMessage(changedFiles, config, 'all tracked changes');
        await gitService.commitAllModified(commitMessage);
        return commitMessage;
    }

    async commitStaged(repoRoot: string, config: Config): Promise<string> {
        const gitService = new GitService(repoRoot);
        const status = await gitService.getStatus();
        const changedFiles = this.collectChangedFiles(status, true);
        if (changedFiles.length === 0) {
            throw new Error(AI_COMMIT_NO_STAGED_FILES_ERROR);
        }

        const commitMessage = await this.generateCommitMessage(changedFiles, config, AI_COMMIT_USER_SCOPE_STAGED);
        await gitService.commit(commitMessage);
        return commitMessage;
    }

    async getStagedFiles(repoRoot: string): Promise<string[]> {
        const status = await new GitService(repoRoot).getStatus();
        return this.collectStagedPaths(status);
    }

    private static resolveHost(endpoint: string): string {
        {
            const url = new URL(endpoint);
            return `${url.protocol}//${url.host}`;
        }
    }

    private setEndpoint(endpoint: string): void {
        const nextHost = ExplorerGitActionRunner.resolveHost(endpoint);
        if (nextHost === this.host) {
            return;
        }

        this.host = nextHost;
        this.ollama = new AIService(this.host);
    }

    private collectChangedFiles(status: StatusResult, stagedOnly: boolean, trackedOnly: boolean = false): string[] {
        return status.files
            .filter(file => stagedOnly ? this.isStagedFile(file) : this.isChangedFile(file))
            .filter(file => !trackedOnly || this.isTrackedFile(file))
            .map(file => this.formatChangedFile(file));
    }

    private collectStagedPaths(status: StatusResult): string[] {
        return status.files
            .filter(file => this.isStagedFile(file))
            .map(file => file.path);
    }

    private isChangedFile(file: FileStatusResult): boolean {
        return file.index !== GIT_NO_CHANGE_STATUS || file.working_dir !== GIT_NO_CHANGE_STATUS;
    }

    private isTrackedFile(file: FileStatusResult): boolean {
        return file.index !== GIT_UNTRACKED_STATUS || file.working_dir !== GIT_UNTRACKED_STATUS;
    }

    private isStagedFile(file: FileStatusResult): boolean {
        return file.index !== GIT_NO_CHANGE_STATUS && file.index !== GIT_UNTRACKED_STATUS;
    }

    private formatChangedFile(file: FileStatusResult): string {
        const statusCode = this.formatStatusCode(file);
        const filePath = file.from
            ? `${file.from}${GIT_RENAME_SEPARATOR}${file.path}`
            : file.path;
        return `${statusCode}${AI_COMMIT_STATUS_SEPARATOR}${filePath}`;
    }

    private formatStatusCode(file: FileStatusResult): string {
        if (file.index === GIT_UNTRACKED_STATUS || file.working_dir === GIT_UNTRACKED_STATUS) {
            return `${GIT_UNTRACKED_STATUS}${GIT_UNTRACKED_STATUS}`;
        }

        const indexStatus = file.index === GIT_NO_CHANGE_STATUS ? GIT_STATUS_PLACEHOLDER : file.index;
        const workingTreeStatus = file.working_dir === GIT_NO_CHANGE_STATUS ? GIT_STATUS_PLACEHOLDER : file.working_dir;
        return `${indexStatus}${workingTreeStatus}`;
    }

    private async generateCommitMessage(changedFiles: string[], config: Config, scope: string): Promise<string> {
        this.setEndpoint((config.explorer?.ai_commit as any)?.endpoint || AI_COMMIT_DEFAULT_HOST);
        const messages: Message[] = [
            { role: 'system', content: AI_COMMIT_SYSTEM_PROMPT },
            {
                role: 'user',
                content: [
                    `${AI_COMMIT_USER_SCOPE_PREFIX} ${scope}`,
                    AI_COMMIT_USER_PROMPT_PREFIX,
                    ...changedFiles,
                ].join(AI_COMMIT_USER_SEPARATOR),
            },
        ];
        const timeoutMs = config.explorer.ai_commit.timeout_secs * AI_COMMIT_TIMEOUT_MULTIPLIER_MS;
        const response = await this.withTimeout(
            this.collectAssistantResponse(config.explorer.ai_commit.model, messages, config.explorer.ai_commit.use_thinking_model),
            timeoutMs,
        );
        const commitMessage = this.sanitizeCommitMessage(response);
        if (!commitMessage) {
            throw new Error(AI_COMMIT_EMPTY_MESSAGE_ERROR);
        }

        return commitMessage;
    }

    private async collectAssistantResponse(model: string, messages: Message[], think: boolean): Promise<string> {
        let response = '';

        for await (const chunk of this.ollama.chatStream(model, messages, think)) {
            response += chunk.content ?? '';
        }

        return response;
    }

    private sanitizeCommitMessage(content: string): string {
        const firstLine = content
            .split(/\r?\n/)
            .map(line => line.trim())
            .find(Boolean);

        if (!firstLine) {
            return '';
        }

        const normalizedMessage = firstLine.replace(AI_COMMIT_QUOTE_PATTERN, '');
        return normalizedMessage.length > AI_COMMIT_MAX_MESSAGE_LENGTH
            ? normalizedMessage.slice(0, AI_COMMIT_MAX_MESSAGE_LENGTH).trimEnd()
            : normalizedMessage;
    }

    private async withTimeout<T>(promise: Promise<T>, timeoutMs: number): Promise<T> {
        let timeoutHandle: NodeJS.Timeout | undefined;

        {
            return await Promise.race([
                promise,
                new Promise<T>((_, reject) => {
                    timeoutHandle = setTimeout(() => reject(new Error(AI_COMMIT_TIMEOUT_ERROR)), timeoutMs);
                }),
            ]);
        }
{
            if (timeoutHandle) {
                clearTimeout(timeoutHandle);
            }
        }
    }
}