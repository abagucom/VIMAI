import { describe, expect, it } from 'vitest';
import { ExplorerViewBuilder } from '../../plugins/plugin-explorer-view-builder/view-builder.js';

describe('ExplorerViewBuilder', () => {
    it('renders selected and unselected items with basename, indentation, and directory markers', () => {
        const lines = ExplorerViewBuilder.renderLines([
            { path: '/workspace/src', isDir: true, depth: 0, rootIndex: 0 },
            { path: '/workspace/src/app.ts', isDir: false, depth: 1, rootIndex: 0 },
            { path: '/workspace/dist', isDir: true, depth: 0, rootIndex: 0 },
        ], 0, new Set(['/workspace/src']));

        expect(lines).toEqual([
            '> ▾ src',
            '      app.ts',
            '  ▸ dist',
        ]);
    });

    it('renders git badges only for changed entries', () => {
        const lines = ExplorerViewBuilder.renderLines([
            { path: '/workspace/new.ts', isDir: false, depth: 0, rootIndex: 0, gitStatus: 'staged-added' },
            { path: '/workspace/src', isDir: true, depth: 0, rootIndex: 0, gitStatus: 'modified' },
            { path: '/workspace/clean.ts', isDir: false, depth: 0, rootIndex: 0 },
        ], 1, new Set(['/workspace/src']));

        expect(lines).toEqual([
            '  {green-fg}A{/green-fg}   new.ts',
            '> {green-fg}*{/green-fg} ▾ src',
            '    clean.ts',
        ]);
    });

    it('renders selectable git action rows', () => {
        const lines = ExplorerViewBuilder.renderActionLines(['Stage All', 'Commit Staged'], 1);

        expect(lines).toEqual([
            '  Stage All',
            '> Commit Staged',
        ]);
    });
});