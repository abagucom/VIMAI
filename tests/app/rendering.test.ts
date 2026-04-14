import { beforeEach, describe, expect, it, vi } from 'vitest';

const { listMock } = vi.hoisted(() => ({
    listMock: vi.fn(),
}));

vi.mock('blessed', () => ({
    __esModule: true,
    list: listMock,
    log: vi.fn(),
    box: vi.fn(),
    screen: vi.fn(),
}));

import { AppRenderer } from '../../src/app/rendering';

describe('AppRenderer', () => {
    beforeEach(() => {
        listMock.mockReset();
        listMock.mockReturnValue({});
    });

    it('enables tag parsing for the sidebar', () => {
        AppRenderer.createSidebar({} as any);

        expect(listMock).toHaveBeenCalledWith(expect.objectContaining({
            label: ' EXPLORER ',
            keys: false,
            tags: true,
        }));
    });

    it('disables Blessed keyboard selection for the nav list', () => {
        AppRenderer.createSidebarNav({} as any);

        expect(listMock).toHaveBeenCalledWith(expect.objectContaining({
            label: ' NAV ',
            keys: false,
        }));
    });
});