import { describe, it, expect } from 'vitest';
import { GitViewBuilder } from '../../../../../plugins/git/view/view-builder.js';
import { GitItemType } from '../../../../../plugins/git/core/git.types.js';

describe('GitViewBuilder', () => {
    const mockStatus = {
        staged: ['staged.txt'],
        modified: ['modified.txt'],
        not_added: ['new.txt']
    };
    const mockBranches = {
        all: ['main', 'feature']
    };

    it('buildItems creates correct structure', () => {
        const items = GitViewBuilder.buildItems(mockStatus, mockBranches, 'main');

        expect(items.find((i: any) => i.label === 'Branch: main')).toBeDefined();
        expect(items.find((i: any) => i.payload === 'fetch')).toBeDefined();
        expect(items.find((i: any) => i.payload === 'clone_recursive')).toBeDefined();
        expect(items.find((i: any) => i.label === 'staged.txt' && i.staged === true)).toBeDefined();
        expect(items.find((i: any) => i.label === 'modified.txt' && i.staged === false)).toBeDefined();
        expect(items.find((i: any) => i.label === 'feature' && i.type === GitItemType.Branch)).toBeDefined();
    });

    it('renderLines adds markers', () => {
        const items = [
            { type: GitItemType.File, label: 'file1', staged: true },
            { type: GitItemType.File, label: 'file2', staged: false }
        ];
        const lines = GitViewBuilder.renderLines(items, 1);

        expect(lines[0]).toBe('  file1');
        expect(lines[1]).toBe('> file2');
    });

    it('builds clone actions when no repository is available', () => {
        const items = GitViewBuilder.buildNoRepositoryItems();

        expect(items[0].label).toContain('No git repository');
        expect(items.find((item: any) => item.payload === 'clone')).toBeDefined();
        expect(items.find((item: any) => item.payload === 'clone_recursive')).toBeDefined();
    });
});
