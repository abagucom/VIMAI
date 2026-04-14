import { describe, it, expect, vi, beforeEach } from 'vitest';
import { ExplorerService } from '../../../plugins/explorer/explorer.service.js';
import fs from 'fs-extra';

vi.mock('fs-extra');

describe('ExplorerService', () => {
    beforeEach(() => {
        vi.clearAllMocks();
    });

    it('scanRoots calls readdir and recurses into expanded dirs', async () => {
        vi.mocked(fs.readdir).mockImplementation(async (dir: string) => {
            if (dir === '/root') {
                return ['dir1', 'file1.txt'] as any;
            }

            if (dir === '/root/dir1') {
                return ['nested.txt'] as any;
            }

            return [] as any;
        });
        vi.mocked(fs.stat).mockImplementation(async (fullPath: string) => ({
            isDirectory: () => fullPath === '/root/dir1',
        } as any));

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
});
