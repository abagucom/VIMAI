import { beforeEach, describe, expect, it, vi } from 'vitest';

const { replaceMock, searchMock } = vi.hoisted(() => ({
    replaceMock: vi.fn(),
    searchMock: vi.fn(),
}));

vi.mock( '../../../../../plugins/search/engine/search.engine.js', () => ({
    SearchEngine: {
        replace: replaceMock,
        search: searchMock,
    },
}));

import { SearchService } from '../../../../../plugins/search/core/search.service.js';

describe('SearchService', () => {
    beforeEach(() => {
        vi.clearAllMocks();
    });

    it('delegates executeSearch with the expected search options', async () => {
        searchMock.mockResolvedValue([{ path: '/workspace/app.ts' }]);

        const service = new SearchService();
        const result = await service.executeSearch('/workspace', 'needle', true, false);

        expect(searchMock).toHaveBeenCalledWith('/workspace', 'needle', {
            caseSensitive: true,
            wholeWord: false,
            maxResults: Number.MAX_SAFE_INTEGER,
            maxFileBytes: 1024 * 1024,
        });
        expect(result).toEqual([{ path: '/workspace/app.ts' }]);
    });

    it('delegates executeReplace with preserve-case and target-file options', async () => {
        replaceMock.mockResolvedValue(3);

        const service = new SearchService();
        const result = await service.executeReplace('/workspace', 'needle', 'replacement', false, true, true, ['/workspace/app.ts']);

        expect(replaceMock).toHaveBeenCalledWith('/workspace', 'needle', 'replacement', {
            caseSensitive: false,
            wholeWord: true,
            maxResults: Number.MAX_SAFE_INTEGER,
            maxFileBytes: 1024 * 1024,
            preserveCase: true,
            targetFiles: ['/workspace/app.ts'],
        });
        expect(result).toBe(3);
    });
});