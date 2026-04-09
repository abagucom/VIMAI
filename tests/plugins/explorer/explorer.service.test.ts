import { describe, it, expect, vi, beforeEach } from 'vitest';
import { ExplorerService } from '../../../src/plugins/explorer/explorer.service';
import * as fs from 'fs-extra';

vi.mock('fs-extra');

describe('ExplorerService', () => {
    beforeEach(() => {
        vi.clearAllMocks();
    });

    it('scanRoots calls readdir', async () => {
        vi.mocked(fs.readdir).mockResolvedValue(['file1.txt', 'dir1'] as any);
        vi.mocked(fs.stat).mockResolvedValue({ isDirectory: () => false } as any);
        
        const service = new ExplorerService();
        const items = await service.scanRoots(['/root'], new Set());
        
        expect(fs.readdir).toHaveBeenCalledWith('/root');
        expect(items.length).toBe(2);
    });
});
