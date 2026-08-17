import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { FileSearchPlugin } from '../../../../../plugins/search/engine/file-search.plugin.js';
import fs from 'fs-extra';
import os from 'os';
import path from 'path';

const CUSTOM_FILE_SEARCH_COMMAND = ['printf "./custom-match.ts\\n"'];

function buildConfig(listCommands: string[] = ['find . -maxdepth 6 -not -path "*/.*" -ipath "*$QUERY*"']): any {
    return {
        file_search: {
            commands: {
                list: listCommands,
            },
        },
    };
}

describe('FileSearchPlugin', () => {
    let root: string;
    let plugin: FileSearchPlugin;
    const logPath = path.join(process.cwd(), 'temp', 'file_search.log');

    beforeEach(async () => {
        root = await fs.mkdtemp(path.join(os.tmpdir(), 'vimai-file-search-'));
        await fs.ensureDir(path.join(root, 'src'));
        await fs.writeFile(path.join(root, 'src', 'target-file.ts'), 'console.log("ok")');
        await fs.writeFile(path.join(root, 'README.md'), '# test');
        plugin = new FileSearchPlugin(root);
    });

    afterEach(async () => {
        await fs.remove(root);
        await fs.remove(logPath);
    });

    it('search uses the configured list command and updates results', async () => {
        await plugin.search('target', buildConfig());

        expect((plugin as any).results).toContain('src/target-file.ts');
    });

    it('supports overriding the file search command from config', async () => {
        await plugin.search('ignored', buildConfig(CUSTOM_FILE_SEARCH_COMMAND));

        expect((plugin as any).results).toEqual(['custom-match.ts']);
    });

    it('logs readable file search activity', async () => {
        await plugin.search('target', buildConfig());

        const content = await fs.readFile(logPath, 'utf-8');
        expect(content).toContain('found 1 files for "target"');
    });

    it('handleKey Enter returns OpenFile command', async () => {
        (plugin as any).results = ['test.ts'];
        (plugin as any).selected = 0;

        const commands = plugin.handleKey('', { name: 'enter' }, buildConfig() as any);
        expect(commands[0].type).toBe('OpenFile');
        expect(commands[0].payload.path).toContain('test.ts');
    });

    it('maps rendered rows back to file results for universal sidebar activation', () => {
        (plugin as any).results = ['test.ts'];

        const commands = plugin.handleSelect(2);

        expect(plugin.selectedIndex()).toBe(2);
        expect(commands[0].type).toBe('OpenFile');
        expect(commands[0].payload.path).toContain('test.ts');
    });

    it('persistState and restoreState round trip', () => {
        const state = { query: 'test', results: ['file.ts'] };
        plugin.restoreState(root, state);
        expect(plugin.persistState()).toEqual(state);
    });

    it('updates cwd when the host workspace changes', () => {
        plugin.onRootsChanged?.(['/alternate']);
        expect((plugin as any).cwd).toBe('/alternate');
    });
});
