import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import * as path from 'path';
import fs from 'fs-extra';
import { findSwapFiles, processSwapFiles } from '../../../../src/utils/fs/swap-file.js';

describe('swap-file utility', () => {
    const testDir = path.join(process.cwd(), 'temp', 'test-swap-file');
    const targetFile = path.join(testDir, 'sample.ts');
    const swapFileSwp = path.join(testDir, '.sample.ts.swp');
    const swapFileSwo = path.join(testDir, '.sample.ts.swo');

    beforeEach(async () => {
        await fs.ensureDir(testDir);
        await fs.writeFile(targetFile, 'const a = 1;');
    });

    afterEach(async () => {
        await fs.remove(testDir);
    });

    it('returns empty array when no swap file exists', () => {
        const found = findSwapFiles(targetFile);
        expect(found).toEqual([]);
    });

    it('detects .swp and .swo swap files', async () => {
        await fs.writeFile(swapFileSwp, 'swap content');
        await fs.writeFile(swapFileSwo, 'swap content 2');

        const found = findSwapFiles(targetFile);
        expect(found).toContain(swapFileSwp);
        expect(found).toContain(swapFileSwo);
    });

    it('deletes swap files when action is delete', async () => {
        await fs.writeFile(swapFileSwp, 'swap content');
        await fs.writeFile(swapFileSwo, 'swap content 2');

        const result = processSwapFiles(targetFile, 'delete');

        expect(result.deletedSwapFiles).toContain(swapFileSwp);
        expect(result.deletedSwapFiles).toContain(swapFileSwo);
        expect(await fs.pathExists(swapFileSwp)).toBe(false);
        expect(await fs.pathExists(swapFileSwo)).toBe(false);
        expect(await fs.pathExists(targetFile)).toBe(true);
    });

    it('does not delete swap files when action is edit_anyway', async () => {
        await fs.writeFile(swapFileSwp, 'swap content');

        const result = processSwapFiles(targetFile, 'edit_anyway', testDir);

        expect(result.deletedSwapFiles).toEqual([]);
        expect(await fs.pathExists(swapFileSwp)).toBe(true);
    });

    it('detects and deletes swap files in Neovim state directory', async () => {
        const nvimSwapDir = path.join(testDir, '.vimai', 'nvim', 'state', 'nvim', 'swap');
        await fs.ensureDir(nvimSwapDir);
        const encodedSwap = path.join(nvimSwapDir, '%temp%test-swap-file%sample.ts.swp');
        await fs.writeFile(encodedSwap, 'nvim swap content');

        const result = processSwapFiles(targetFile, 'delete', testDir);

        expect(result.deletedSwapFiles).toContain(encodedSwap);
        expect(await fs.pathExists(encodedSwap)).toBe(false);
    });
});
