import { describe, it, expect, beforeEach } from 'vitest';
import { SearchPlugin, SearchMatch } from '../../../src/plugins/search/search.plugin';
import * as path from 'path';

describe('SearchPlugin', () => {
    const root = '/workspace';
    let plugin: SearchPlugin;

    beforeEach(() => {
        plugin = new SearchPlugin(root);
    });

    it('parseGrepLine resolves relative and absolute paths', () => {
        const relativeLine = 'src/lib.rs:5:hello world';
        const relativeMatch = plugin.parseGrepLine(relativeLine);
        expect(relativeMatch?.relative_path).toBe('src/lib.rs');
        expect(relativeMatch?.path).toBe(path.join(root, 'src/lib.rs'));

        const absoluteLine = '/tmp/app.rs:9:world';
        const absoluteMatch = plugin.parseGrepLine(absoluteLine);
        expect(absoluteMatch?.path).toBe('/tmp/app.rs');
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
        (plugin as any).focus = 3; // Results focus
        (plugin as any).results = [{ relative_path: 'a' }, { relative_path: 'b' }];
        
        plugin.handleKey('', { name: 'down' }, {} as any);
        expect((plugin as any).selected).toBe(1);
        
        plugin.handleKey('', { name: 'up' }, {} as any);
        expect((plugin as any).selected).toBe(0);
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
        expect((plugin as any).focus).toBe(0);
    });

    it('handleKey escape behavior', () => {
        (plugin as any).query = 'todo';
        (plugin as any).results = [{ relative_path: 'a' }];
        
        const commands = plugin.handleKey('', { name: 'escape' }, {} as any);
        expect(commands).toEqual([{ type: 'ClearStatus' }]);
        expect((plugin as any).query).toBe('');
        expect((plugin as any).results.length).toBe(0);

        const nextCommands = plugin.handleKey('', { name: 'escape' }, {} as any);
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
        plugin2.restoreState(root, state);

        const persisted = plugin2.persistState();
        expect(persisted.query).toBe('query-test');
        expect(persisted.replacement).toBe('replace-test');
        expect(persisted.wholeWord).toBe(true);
        expect(persisted.caseSensitive).toBe(true);
        expect(persisted.results).toEqual(state.results);
    });

    it('search clears results for blank query', async () => {
        (plugin as any).results = [{ relative_path: 'a' }];
        (plugin as any).searched = true;
        
        await plugin.search('   ');
        
        expect((plugin as any).results.length).toBe(0);
        expect((plugin as any).searched).toBe(false);
    });
});

