import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ExplorerGitActionRunner } from '../../plugins/plugin-explorer-git/explorer.git-actions.js';

const mockCommit = vi.fn();
const mockCommitAll = vi.fn();
const mockGetStatus = vi.fn();
const mockStageAll = vi.fn();
const mockUnstageAll = vi.fn();
const mockDiscardUnstagedChanges = vi.fn();
const mockUnstageFile = vi.fn();
const mockChatStream = vi.fn();

vi.mock( '../../../../plugins/git/core/git.service.js', () => ({
    GitService: vi.fn().mockImplementation(function () {
        return {
            getStatus: mockGetStatus,
            stageAll: mockStageAll,
            unstageAll: mockUnstageAll,
            discardUnstagedChanges: mockDiscardUnstagedChanges,
            unstageFile: mockUnstageFile,
            commitAll: mockCommitAll,
            commit: mockCommit,
        };
    }),
}));

vi.mock( '../../../../src/core/ai/ai-service/part1/ai.service.js', () => ({
    AIService: vi.fn().mockImplementation(function () {
        return {
            chatStream: mockChatStream,
        };
    }),
}));

describe('ExplorerGitActionRunner', () => {
    const config = {
        explorer: {
            ai_commit: {
                model: 'gemma-3-270m-q4_k_m',
                use_thinking_model: false,
                timeout_secs: 1,
            },
        },
        aicoder: {
            endpoint: 'http://127.0.0.1:11434/api/generate',
        },
    } as any;

    beforeEach(() => {
        vi.clearAllMocks();
    });

    it('stages all changes through the git service', async () => {
        const runner = new ExplorerGitActionRunner();

        await runner.stageAll('/workspace');

        expect(mockStageAll).toHaveBeenCalledTimes(1);
    });

    it('generates an AI commit message and commits all changed files', async () => {
        mockGetStatus.mockResolvedValue({
            files: [
                { path: 'src/app.ts', index: 'M', working_dir: ' ' },
                { path: 'README.md', index: '?', working_dir: '?' },
            ],
        });
        mockChatStream.mockImplementation(async function* () {
            yield { content: 'feat: refresh explorer git actions\n\nextra detail' };
        });

        const runner = new ExplorerGitActionRunner();
        const commitMessage = await runner.stageAllAndCommit('/workspace', config);
        const [, messages] = mockChatStream.mock.calls[0];
        const userMessage = messages[1]?.content ?? '';

        expect(commitMessage).toBe('feat: refresh explorer git actions');
        expect(mockCommitAll).toHaveBeenCalledWith('feat: refresh explorer git actions');
        expect(userMessage).toContain('M. src/app.ts');
        expect(userMessage).toContain('?? README.md');
    });

    it('uses only staged files when committing staged changes', async () => {
        mockGetStatus.mockResolvedValue({
            files: [
                { path: 'src/app.ts', index: 'M', working_dir: ' ' },
                { path: 'src/clean.ts', index: ' ', working_dir: 'M' },
            ],
        });
        mockChatStream.mockImplementation(async function* () {
            yield { content: 'fix: commit staged explorer changes' };
        });

        const runner = new ExplorerGitActionRunner();
        await runner.commitStaged('/workspace', config);
        const [, messages] = mockChatStream.mock.calls[0];
        const userMessage = messages[1]?.content ?? '';

        expect(mockCommit).toHaveBeenCalledWith('fix: commit staged explorer changes');
        expect(userMessage).toContain('M. src/app.ts');
        expect(userMessage).not.toContain('src/clean.ts');
    });

    it('returns the staged file list from git status', async () => {
        mockGetStatus.mockResolvedValue({
            files: [
                { path: 'src/app.ts', index: 'M', working_dir: ' ' },
                { path: 'src/clean.ts', index: ' ', working_dir: 'M' },
                { path: 'README.md', index: 'A', working_dir: ' ' },
            ],
        });

        const runner = new ExplorerGitActionRunner();

        await expect(runner.getStagedFiles('/workspace')).resolves.toEqual(['src/app.ts', 'README.md']);
    });

    it('unstages all changes through the git service', async () => {
        const runner = new ExplorerGitActionRunner();

        await runner.unstageAll('/workspace');

        expect(mockUnstageAll).toHaveBeenCalledTimes(1);
    });

    it('reverts all unstaged changes through the git service', async () => {
        const runner = new ExplorerGitActionRunner();

        await runner.revertAllUnstaged('/workspace');

        expect(mockDiscardUnstagedChanges).toHaveBeenCalledTimes(1);
    });

    it('unstages each requested staged file', async () => {
        const runner = new ExplorerGitActionRunner();

        await runner.unstageFiles('/workspace', ['src/app.ts', 'README.md']);

        expect(mockUnstageFile).toHaveBeenNthCalledWith(1, 'src/app.ts');
        expect(mockUnstageFile).toHaveBeenNthCalledWith(2, 'README.md');
    });
});