import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import * as fs from 'fs-extra';
import * as path from 'path';
import * as os from 'os';
import { execSync } from 'child_process';
import { GitPlugin } from '../../../src/plugins/git/git.plugin';

describe('GitPlugin', () => {
    let testDir: string;

    beforeEach(async () => {
        testDir = path.join(os.tmpdir(), `vimai-git-test-${Date.now()}`);
        await fs.ensureDir(testDir);
        execSync('git init', { cwd: testDir });
        execSync('git config user.email "test@example.com"', { cwd: testDir });
        execSync('git config user.name "Test User"', { cwd: testDir });
    });

    afterEach(async () => {
        await fs.remove(testDir);
    });

    it('detects git status', async () => {
        await fs.writeFile(path.join(testDir, 'file1.txt'), 'hello');
        
        const plugin = new GitPlugin(testDir);
        await plugin.refresh();

        const lines = plugin.renderLines(40);
        expect(lines.some(l => l.includes('file1.txt'))).toBe(true);
    });

    it('shows current branch', async () => {
        const plugin = new GitPlugin(testDir);
        await plugin.refresh();

        const lines = plugin.renderLines(40);
        expect(lines[0]).toMatch(/Branch: (master|main)/);
    });
});
