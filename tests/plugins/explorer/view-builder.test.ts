import { describe, expect, it } from 'vitest';
import { ExplorerViewBuilder } from '../../../plugins/explorer/view-builder.js';

describe('ExplorerViewBuilder', () => {
    it('renders selected and unselected items with basename, indentation, and directory markers', () => {
        const lines = ExplorerViewBuilder.renderLines([
            { path: '/workspace/src', isDir: true, depth: 0, rootIndex: 0 },
            { path: '/workspace/src/app.ts', isDir: false, depth: 1, rootIndex: 0 },
            { path: '/workspace/dist', isDir: true, depth: 0, rootIndex: 0 },
        ], 0, new Set(['/workspace/src']));

        expect(lines).toEqual([
            '> ▼ src',
            '      app.ts',
            '  ▶ dist',
        ]);
    });
});