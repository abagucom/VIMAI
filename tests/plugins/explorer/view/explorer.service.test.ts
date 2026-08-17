import { describe, it, expect, vi, beforeEach } from 'vitest';
import { ExplorerService } from '../../../../plugins/explorer/core/explorer.service.js';
import fs from 'fs-extra';
import { simpleGit, type SimpleGitOptions } from 'simple-git';

vi.mock('fs-extra');
vi.mock('simple-git', () => ({
    simpleGit: vi.fn(),
}));

function resolveSimpleGitBaseDir(options?: string | Partial<SimpleGitOptions>): string {
    return typeof options === 'object' && options !== null && typeof options.baseDir === 'string'
        ? options.baseDir
        : String(options);
}

describe('ExplorerService', () => {
    beforeEach(() => {
        vi.clearAllMocks();
    });

    it('scanRoots calls readdir and recurses into expanded dirs', async () => {
        vi.mocked(fs.readdir)
            .mockResolvedValueOnce(['dir1', 'file1.txt'] as any)
            .mockResolvedValueOnce(['nested.txt'] as any);
        vi.mocked(fs.stat)
            .mockResolvedValueOnce({ isDirectory: () => true } as any)
            .mockResolvedValueOnce({ isDirectory: () => false } as any)
            .mockResolvedValueOnce({ isDirectory: () => false } as any);

        const service = new ExplorerService();
        const items = await service.scanRoots(['/root'], new Set(['/root/dir1']));

        expect(fs.readdir).toHaveBeenCalledWith('/root');
        expect(fs.readdir).toHaveBeenCalledWith('/root/dir1');
        expect(items).toEqual([
            { path: '/root/dir1', isDir: true, depth: 0, rootIndex: 0 },
            { path: '/root/dir1/nested.txt', isDir: false, depth: 1, rootIndex: 0 },
            { path: '/root/file1.txt', isDir: false, depth: 0, rootIndex: 0 },
        ]);
    });

    it('scanDirectoryContents preserves depth and root index', async () => {
        vi.mocked(fs.readdir).mockResolvedValue(['child.ts'] as any);
        vi.mocked(fs.stat).mockResolvedValue({ isDirectory: () => false } as any);

        const service = new ExplorerService();
        const items = await service.scanDirectoryContents('/root/feature', 2, 7, new Set());

        expect(items).toEqual([
            { path: '/root/feature/child.ts', isDir: false, depth: 2, rootIndex: 7 },
        ]);
    });

    it('swallows filesystem errors while scanning', async () => {
        vi.mocked(fs.readdir).mockRejectedValue(new Error('missing'));

        const service = new ExplorerService();

        await expect(service.scanRoots(['/missing'], new Set())).resolves.toEqual([]);
    });

    it('treats stat failures as non-directories', async () => {
        vi.mocked(fs.readdir).mockResolvedValue(['mystery'] as any);
        vi.mocked(fs.stat).mockRejectedValue(new Error('denied'));

        const service = new ExplorerService();
        const items = await service.scanRoots(['/root'], new Set());

        expect(items).toEqual([
            { path: '/root/mystery', isDir: false, depth: 0, rootIndex: 0 },
        ]);
    });

    it('creates directories and files through fs-extra helpers', async () => {
        vi.mocked(fs.ensureDir).mockResolvedValue(undefined as any);
        vi.mocked(fs.ensureFile).mockResolvedValue(undefined as any);

        const service = new ExplorerService();

        await service.createEntry('/root', 'folder', true);
        await service.createEntry('/root', 'file.txt', false);

        expect(fs.ensureDir).toHaveBeenCalledWith('/root/folder');
        expect(fs.ensureFile).toHaveBeenCalledWith('/root/file.txt');
    });

    it('deleteEntry moves the item to a unique trash path and returns it', async () => {
        vi.mocked(fs.ensureDir).mockResolvedValue(undefined as any);
        vi.mocked(fs.move).mockResolvedValue(undefined as any);

        const service = new ExplorerService();
        const trashPath = await service.deleteEntry('/root/file.ts');

        expect(fs.move).toHaveBeenCalledTimes(1);
        const [src, dest] = vi.mocked(fs.move).mock.calls[0] as unknown as [string, string];
        expect(src).toBe('/root/file.ts');
        expect(dest).toContain('file.ts');
        expect(trashPath).toBe(dest);
    });

    it('restoreEntry moves the item from trash back to its original path', async () => {
        vi.mocked(fs.ensureDir).mockResolvedValue(undefined as any);
        vi.mocked(fs.move).mockResolvedValue(undefined as any);

        const service = new ExplorerService();
        await service.restoreEntry('/tmp/.vimai_trash/12345_file.ts', '/root/file.ts');

        expect(fs.ensureDir).toHaveBeenCalledWith('/root');
        expect(fs.move).toHaveBeenCalledWith('/tmp/.vimai_trash/12345_file.ts', '/root/file.ts');
    });

    it('maps staged added and staged updated files from git status', async () => {
        vi.mocked(fs.stat).mockResolvedValue({ isDirectory: () => true } as any);
        vi.mocked(simpleGit).mockImplementation((options?: string | Partial<SimpleGitOptions>) => {
            const cwd = resolveSimpleGitBaseDir(options);

            return {
                raw: vi.fn(async (args: string[]) => {
                    if (cwd === '/repos/app' && args[0] === 'rev-parse') {
                        return '/repos/app\n';
                    }

                    if (cwd === '/repos/app' && args.includes('status')) {
                        return 'A  new.ts\nM  edited.ts\n';
                    }

                    throw new Error(`Unexpected git command for ${cwd}: ${args.join(' ')}`);
                }),
            } as unknown as ReturnType<typeof simpleGit>;
        });

        const service = new ExplorerService();
        const items = await service.decorateGitStatuses([
            { path: '/repos/app/new.ts', isDir: false, depth: 0, rootIndex: 0 },
            { path: '/repos/app/edited.ts', isDir: false, depth: 0, rootIndex: 0 },
        ], ['/repos/app']);

        expect(items).toEqual([
            { path: '/repos/app/new.ts', isDir: false, depth: 0, rootIndex: 0, gitStatus: 'staged-added' },
            { path: '/repos/app/edited.ts', isDir: false, depth: 0, rootIndex: 0, gitStatus: 'staged-updated' },
        ]);
    });

    it('maps quoted git porcelain paths back to their real file names', async () => {
        vi.mocked(fs.stat).mockResolvedValue({ isDirectory: () => true } as any);
        vi.mocked(simpleGit).mockImplementation((options?: string | Partial<SimpleGitOptions>) => {
            const cwd = resolveSimpleGitBaseDir(options);

            return {
                raw: vi.fn(async (args: string[]) => {
                    if (cwd === '/repos/app' && args[0] === 'rev-parse') {
                        return '/repos/app\n';
                    }

                    if (cwd === '/repos/app' && args.includes('status')) {
                        return ' M " test4.rs"\n';
                    }

                    throw new Error(`Unexpected git command for ${cwd}: ${args.join(' ')}`);
                }),
            } as unknown as ReturnType<typeof simpleGit>;
        });

        const service = new ExplorerService();
        const items = await service.decorateGitStatuses([
            { path: '/repos/app/ test4.rs', isDir: false, depth: 0, rootIndex: 0 },
        ], ['/repos/app']);

        expect(items).toEqual([
            { path: '/repos/app/ test4.rs', isDir: false, depth: 0, rootIndex: 0, gitStatus: 'modified' },
        ]);
    });

    it('propagates descendant git changes to the displayed repo root directory', async () => {
        vi.mocked(fs.stat).mockResolvedValue({ isDirectory: () => true } as any);
        vi.mocked(fs.pathExists).mockImplementation(async (targetPath: string) => targetPath === '/repos/app/.git');
        vi.mocked(simpleGit).mockImplementation((options?: string | Partial<SimpleGitOptions>) => {
            const cwd = resolveSimpleGitBaseDir(options);

            return {
                raw: vi.fn(async (args: string[]) => {
                    if (cwd === '/repos') {
                        throw new Error(`Not a repo: ${args.join(' ')}`);
                    }

                    if (cwd === '/repos/app' && args.includes('status')) {
                        return ' M src/file.ts\n';
                    }

                    throw new Error(`Unexpected git command for ${cwd}: ${args.join(' ')}`);
                }),
            } as unknown as ReturnType<typeof simpleGit>;
        });

        const service = new ExplorerService();
        const items = await service.decorateGitStatuses([
            { path: '/repos/app', isDir: true, depth: 0, rootIndex: 0 },
        ], ['/repos']);

        expect(items).toEqual([
            { path: '/repos/app', isDir: true, depth: 0, rootIndex: 0, gitStatus: 'modified' },
        ]);
    });
});
