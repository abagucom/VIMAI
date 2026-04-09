import { describe, it, expect } from 'vitest';
import { SearchPlugin, SearchMatch } from '../../../src/plugins/search/search.plugin';
import * as path from 'path';

describe('SearchPlugin', () => {
    const root = '/workspace';
    const plugin = new SearchPlugin(root);

    it('parseGrepLine resolves relative paths', () => {
        const line = 'src/lib.rs:5:hello world';
        const match = plugin.parseGrepLine(line);
        
        expect(match).not.toBeNull();
        if (match) {
            expect(match.relative_path).toBe('src/lib.rs');
            expect(match.line_number).toBe(5);
            expect(match.preview).toBe('hello world');
            expect(match.path).toBe(path.join(root, 'src/lib.rs'));
        }
    });

    it('persistState and restoreState round trip', () => {
        const mockResults: SearchMatch[] = [{
            path: '/tmp/test.ts',
            relative_path: 'test.ts',
            line_number: 10,
            column: 0,
            preview: 'console.log("hello")'
        }];
        
        const state = {
            query: 'hello',
            results: mockResults
        };

        const plugin2 = new SearchPlugin(root);
        plugin2.restoreState(root, state);

        const persisted = plugin2.persistState();
        expect(persisted.query).toBe('hello');
        expect(persisted.results).toEqual(mockResults);
    });

    it('navigation updates selected index', () => {
        const plugin3 = new SearchPlugin(root);
        // Manually inject results for testing navigation
        (plugin3 as any).results = [
            { relative_path: 'a' },
            { relative_path: 'b' }
        ];
        
        plugin3.handleKey('', { name: 'down' }, {} as any);
        expect((plugin3 as any).selected).toBe(1);
        
        plugin3.handleKey('', { name: 'up' }, {} as any);
        expect((plugin3 as any).selected).toBe(0);
    });
});
