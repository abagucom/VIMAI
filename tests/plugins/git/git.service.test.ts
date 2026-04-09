import { describe, it, expect, vi, beforeEach } from 'vitest';
import { GitService } from '../../../src/plugins/git/git.service';
import { simpleGit } from 'simple-git';

vi.mock('simple-git');

describe('GitService', () => {
    let service: GitService;
    let mockGit: any;

    beforeEach(() => {
        vi.clearAllMocks();
        mockGit = {
            status: vi.fn(),
            branch: vi.fn(),
            add: vi.fn(),
            reset: vi.fn(),
            commit: vi.fn(),
            push: vi.fn(),
            pull: vi.fn(),
            fetch: vi.fn(),
            checkout: vi.fn(),
            diff: vi.fn(),
        };
        vi.mocked(simpleGit).mockReturnValue(mockGit);
        service = new GitService('/root');
    });

    it('getStatus calls git.status', async () => {
        await service.getStatus();
        expect(mockGit.status).toHaveBeenCalled();
    });

    it('stageFile calls git.add', async () => {
        await service.stageFile('test.txt');
        expect(mockGit.add).toHaveBeenCalledWith('test.txt');
    });

    it('unstageFile calls git.reset', async () => {
        await service.unstageFile('test.txt');
        expect(mockGit.reset).toHaveBeenCalledWith(['HEAD', 'test.txt']);
    });

    it('unstageAll calls git.reset with HEAD', async () => {
        await service.unstageAll();
        expect(mockGit.reset).toHaveBeenCalledWith(['HEAD']);
    });

    it('formatRemoteSummary matches Rust granularity', () => {
        expect(GitService.formatRemoteSummary(0, 0)).toBe('');
        expect(GitService.formatRemoteSummary(1, 0)).toBe(' | ahead 1');
        expect(GitService.formatRemoteSummary(0, 2)).toBe(' | behind 2');
        expect(GitService.formatRemoteSummary(1, 2)).toBe(' | ahead 1 behind 2');
    });
});
