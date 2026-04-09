import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import { SearchEngine } from '../../../src/plugins/search/search.engine.js';
import * as fs from 'fs/promises';
import * as path from 'path';
import * as os from 'os';

describe('SearchEngine', () => {
    let testDir: string;

    beforeEach(async () => {
        testDir = await fs.mkdtemp(path.join(os.tmpdir(), 'vimai-search-test-'));
        await fs.writeFile(path.join(testDir, 'test1.txt'), 'Hello world\nThis is a test');
        await fs.writeFile(path.join(testDir, 'test2.txt'), 'Another file\nHELLO WORLD');
    });

    afterEach(async () => {
        await fs.rm(testDir, { recursive: true, force: true });
    });

    it('should find matches case-insensitively by default', async () => {
        const matches = await SearchEngine.search(testDir, 'hello', {
            caseSensitive: false,
            wholeWord: false,
            maxResults: 10,
            maxFileBytes: 1000
        });
        expect(matches.length).toBe(2);
    });

    it('should find matches case-sensitively', async () => {
        const matches = await SearchEngine.search(testDir, 'Hello', {
            caseSensitive: true,
            wholeWord: false,
            maxResults: 10,
            maxFileBytes: 1000
        });
        expect(matches.length).toBe(1);
    });

    it('should perform replacement in files', async () => {
        const replacedCount = await SearchEngine.replace(testDir, 'Hello', 'Hi', {
            caseSensitive: true,
            wholeWord: false,
            maxResults: 10,
            maxFileBytes: 1000
        });
        expect(replacedCount).toBe(1);
        const content = await fs.readFile(path.join(testDir, 'test1.txt'), 'utf-8');
        expect(content).toContain('Hi world');
    });
});
