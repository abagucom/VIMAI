import { beforeEach, describe, expect, it, vi } from 'vitest';

const { readClipboardTextMock, copyToClipboardMock } = vi.hoisted(() => ({
    readClipboardTextMock: vi.fn(),
    copyToClipboardMock: vi.fn(),
}));

vi.mock( '../../../../src/utils/system/clipboard/clipboard.js', () => ({
    readClipboardText: readClipboardTextMock,
    copyToClipboard: copyToClipboardMock,
}));

import { ClipboardService } from '../../../../plugins/aicoder/services/clipboard.service.js';

describe('ClipboardService', () => {
    beforeEach(() => {
        vi.clearAllMocks();
    });

    it('writes text to the system clipboard', async () => {
        await ClipboardService.writeText('copied text');

        expect(copyToClipboardMock).toHaveBeenCalledWith('copied text');
    });

    it('reads text from the system clipboard', async () => {
        readClipboardTextMock.mockResolvedValue('pasted text');

        expect(await ClipboardService.readText()).toBe('pasted text');
        expect(readClipboardTextMock).toHaveBeenCalledTimes(1);
    });
});