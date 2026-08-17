import fs from 'fs-extra';
import path from 'path';
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { SearchPlugin } from '../../../../../plugins/search/core/search.plugin.js';

describe('SearchPlugin', () => {
    const root = '/workspace';
    const logPath = path.join(process.cwd(), 'temp', 'search.log');
    let plugin: SearchPlugin;

    beforeEach(() => {
        plugin = new SearchPlugin(root);
        (plugin as any).service = {
            executeSearch: vi.fn().mockResolvedValue([]),
            executeReplace: vi.fn().mockResolvedValue(1),
        };
    });

    afterEach(async () => {
        await fs.remove(logPath);
    });

    it('parseGrepLine resolves relative and absolute paths', () => {
        const relativeLine = 'src/lib.ts:5:hello world';
        const relativeMatch = plugin.parseGrepLine(relativeLine);
        expect(relativeMatch?.relative_path).toBe('src/lib.ts');
        expect(relativeMatch?.path).toBe(path.join(root, 'src/lib.ts'));

        const absoluteLine = '/tmp/app.ts:9:world';
        const absoluteMatch = plugin.parseGrepLine(absoluteLine);
        expect(absoluteMatch?.path).toBe('/tmp/app.ts');
        expect(absoluteMatch?.preview).toBe('world');
    });

    it('clearResults resets state', () => {
        (plugin as any).query = 'abc';
        (plugin as any).results = [{ relative_path: 'a' }];
        (plugin as any).selected = 4;
        (plugin as any).searched = true;

        plugin.clearResults();

        expect((plugin as any).results).toEqual([]);
        expect((plugin as any).selected).toBe(0);
        expect((plugin as any).searched).toBe(false);
    });

    it('buildSearchFlags joins enabled flags only', () => {
        (plugin as any).caseSensitive = true;
        (plugin as any).wholeWord = false;
        expect((plugin as any).buildSearchFlags()).toBe('');

        (plugin as any).caseSensitive = false;
        (plugin as any).wholeWord = true;
        expect((plugin as any).buildSearchFlags()).toBe('-i -w');
    });

    it('handleKey navigation in results focus', () => {
        (plugin as any).focus = 5; // Results focus
        (plugin as any).results = [{ relative_path: 'a' }, { relative_path: 'b' }];

        plugin.handleKey('', { name: 'down' }, {} as any);
        expect((plugin as any).selected).toBe(1);

        plugin.handleKey('', { name: 'up' }, {} as any);
        expect((plugin as any).selected).toBe(0);
    });

    it('handleSelect maps clicked result rows to the correct match', async () => {
        (plugin as any).results = [
            { path: '/workspace/a.ts', relative_path: 'a.ts', line_number: 2, column: 1, preview: 'alpha' },
            { path: '/workspace/b.ts', relative_path: 'b.ts', line_number: 4, column: 1, preview: 'beta' },
        ];

        const commands = await plugin.handleSelect(11);

        expect((plugin as any).focus).toBe(5);
        expect((plugin as any).selected).toBe(1);
        expect(commands).toEqual([
            {
                type: 'OpenFile',
                payload: { path: '/workspace/b.ts', line_number: 4, focus: true, add_to_open_editors: true },
            },
        ]);
    });

    it('handleSelect toggles search flags from the rendered control rows', async () => {
        const searchSpy = vi.spyOn(plugin, 'search').mockResolvedValue(undefined);

        await plugin.handleSelect(2);
        await plugin.handleSelect(3);
        await plugin.handleSelect(4);

        expect((plugin as any).wholeWord).toBe(true);
        expect((plugin as any).caseSensitive).toBe(true);
        expect((plugin as any).preserveCase).toBe(true);
        expect(searchSpy).toHaveBeenNthCalledWith(1, '');
        expect(searchSpy).toHaveBeenNthCalledWith(2, '');
    });

    it('handleKey tab cycles focus', () => {
        expect((plugin as any).focus).toBe(0);
        plugin.handleKey('', { name: 'tab' }, {} as any);
        expect((plugin as any).focus).toBe(1);
        plugin.handleKey('', { name: 'tab' }, {} as any);
        expect((plugin as any).focus).toBe(2);
        plugin.handleKey('', { name: 'tab' }, {} as any);
        expect((plugin as any).focus).toBe(3);
        plugin.handleKey('', { name: 'tab' }, {} as any);
        expect((plugin as any).focus).toBe(4);
        plugin.handleKey('', { name: 'tab' }, {} as any);
        expect((plugin as any).focus).toBe(5);
        plugin.handleKey('', { name: 'tab' }, {} as any);
        expect((plugin as any).focus).toBe(0);
    });

    it('handleKey escape behavior', async () => {
        (plugin as any).query = 'todo';
        (plugin as any).results = [{ relative_path: 'a' }];

        const commands = await plugin.handleKey('', { name: 'escape' }, {} as any);
        expect(commands).toEqual([{ type: 'ClearStatus' }]);
        expect((plugin as any).query).toBe('');
        expect((plugin as any).results.length).toBe(0);

        const nextCommands = await plugin.handleKey('', { name: 'escape' }, {} as any);
        expect(nextCommands).toEqual([{ type: 'ActivateView', payload: 'explorer' }]);
    });

    it('persistState and restoreState round trip with flags', () => {
        const state = {
            query: 'query-test',
            replacement: 'replace-test',
            wholeWord: true,
            caseSensitive: true,
            preserveCase: true,
            results: [{ relative_path: 'test' }]
        };

        const plugin2 = new SearchPlugin(root);
        const executeSearch = vi.fn().mockResolvedValue([{ relative_path: 'test', path: '/workspace/test', line_number: 1, column: 1, preview: 'preview' }]);
        (plugin2 as any).service = {
            executeSearch,
            executeReplace: vi.fn().mockResolvedValue(1),
        };
        plugin2.restoreState(root, state);

        const persisted = plugin2.persistState();
        expect(persisted.query).toBe('query-test');
        expect(persisted.replacement).toBe('replace-test');
        expect(persisted.wholeWord).toBe(true);
        expect(persisted.caseSensitive).toBe(true);
        expect(persisted.results).toEqual(state.results);
        expect(executeSearch).toHaveBeenCalledWith(root, 'query-test', true, true);
    });

    it('search clears results for blank query', async () => {
        (plugin as any).results = [{ relative_path: 'a' }];
        (plugin as any).searched = true;

        await plugin.search('   ');

        expect((plugin as any).results.length).toBe(0);
        expect((plugin as any).searched).toBe(false);
    });

    it('logs readable search activity', async () => {
        const executeSearch = vi.fn().mockResolvedValue([
            { path: '/workspace/file.ts', relative_path: 'file.ts', line_number: 1, column: 1, preview: 'todo item' },
        ]);
        (plugin as any).service = {
            executeSearch,
            executeReplace: vi.fn().mockResolvedValue(1),
        };

        await plugin.search('todo');

        const content = await fs.readFile(logPath, 'utf-8');
        expect(content).toContain('found 1 matches for "todo"');
    });

    it('replace selected uses the active result file', async () => {
        const executeReplace = vi.fn().mockResolvedValue(1);
        const executeSearch = vi.fn().mockResolvedValue([]);
        (plugin as any).service = { executeSearch, executeReplace };
        (plugin as any).query = 'todo';
        (plugin as any).replacement = 'done';
        (plugin as any).results = [{ path: '/workspace/file.ts', relative_path: 'file.ts', line_number: 2, column: 1, preview: 'todo' }];
        (plugin as any).focus = 1;

        const commands = await plugin.handleKey('', { name: 'enter' }, {} as any);

        expect(executeReplace).toHaveBeenCalledWith(root, 'todo', 'done', false, false, false, ['/workspace/file.ts']);
        expect(commands).toEqual([{ type: 'SetStatus', payload: 'Replaced 1 matches in 1 file' }]);
    });
});

