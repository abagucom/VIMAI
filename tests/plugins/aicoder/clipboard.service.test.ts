import { beforeEach, describe, expect, it, vi } from 'vitest';

const { readSyncMock, writeSyncMock } = vi.hoisted(() => ({
    readSyncMock: vi.fn(),
    writeSyncMock: vi.fn(),
}));

vi.mock('clipboardy', () => ({
    default: {
        readSync: readSyncMock,
        writeSync: writeSyncMock,
    },
}));

import { ClipboardService } from '../../../plugins/aicoder/clipboard.service.js';

describe('ClipboardService', () => {
    beforeEach(() => {
        vi.clearAllMocks();
    });

    it('writes text to the system clipboard', () => {
        ClipboardService.writeText('copied text');

        expect(writeSyncMock).toHaveBeenCalledWith('copied text');
    });

    it('reads text from the system clipboard', () => {
        readSyncMock.mockReturnValue('pasted text');

        expect(ClipboardService.readText()).toBe('pasted text');
        expect(readSyncMock).toHaveBeenCalledTimes(1);
    });
});