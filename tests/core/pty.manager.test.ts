import { describe, it, expect, vi, beforeEach } from 'vitest';
import { PtyManager } from '../../../src/core/pty.manager.js';
import * as pty from 'node-pty';

vi.mock('node-pty');

describe('PtyManager', () => {
    let ptyManager: PtyManager;

    beforeEach(() => {
        ptyManager = new PtyManager();
    });

    it('spawn creates a pty process', () => {
        const mockPty = { on: vi.fn(), write: vi.fn(), kill: vi.fn() };
        vi.mocked(pty.spawn).mockReturnValue(mockPty as any);

        const proc = ptyManager.spawn('/root', 'nvim -p');
        expect(proc).toBe(mockPty);
        expect(pty.spawn).toHaveBeenCalledWith(expect.any(String), [], expect.objectContaining({ cwd: '/root' }));
        expect(mockPty.write).toHaveBeenCalledWith('nvim -p\r');
    });
});
