import { describe, it, expect, vi, beforeEach } from 'vitest';
import { PtyManager } from '../../../../src/core/system/services/process-io/pty/pty.manager.js';
import * as pty from 'node-pty';

vi.mock('node-pty');

describe('PtyManager', () => {
    let ptyManager: PtyManager;

    beforeEach(() => {
        ptyManager = new PtyManager();
    });

    it('spawn creates a pty process', () => {
        const mockPty = { on: vi.fn(), onData: vi.fn(), onExit: vi.fn(), write: vi.fn(), kill: vi.fn() };
        vi.mocked(pty.spawn).mockReturnValue(mockPty as any);

        const proc = ptyManager.spawn('/root', 'nvim -p');
        expect(proc).toBe(mockPty);
        expect(pty.spawn).toHaveBeenCalledWith(expect.any(String), ['-lc', 'nvim -p'], expect.objectContaining({ cwd: '/root' }));
        expect(mockPty.write).not.toHaveBeenCalled();
    });

    it('does not exec-wrap non-neovim startup commands', () => {
        const mockPty = { on: vi.fn(), onData: vi.fn(), onExit: vi.fn(), write: vi.fn(), kill: vi.fn() };
        vi.mocked(pty.spawn).mockReturnValue(mockPty as any);

        ptyManager.spawn('/root', 'npm run dev');

        expect(mockPty.write).toHaveBeenCalledWith('npm run dev\r');
    });

    it('runs env-prefixed neovim startup commands through a non-interactive shell', () => {
        const mockPty = { on: vi.fn(), onData: vi.fn(), onExit: vi.fn(), write: vi.fn(), kill: vi.fn() };
        vi.mocked(pty.spawn).mockReturnValue(mockPty as any);

        ptyManager.spawn('/root', 'XDG_CONFIG_HOME=/root/.vimai/nvim/config NVIM_APPNAME=vimai nvim -p');

        expect(pty.spawn).toHaveBeenCalledWith(
            expect.any(String),
            ['-lc', 'XDG_CONFIG_HOME=/root/.vimai/nvim/config NVIM_APPNAME=vimai nvim -p'],
            expect.objectContaining({ cwd: '/root' })
        );
        expect(mockPty.write).not.toHaveBeenCalled();
    });

    it('answers split OSC 11 background color queries from neovim startup', () => {
        let onDataHandler: ((data: string) => void) | undefined;
        const mockPty = {
            on: vi.fn(),
            onData: vi.fn((handler: (data: string) => void) => {
                onDataHandler = handler;
            }),
            onExit: vi.fn(),
            write: vi.fn(),
            kill: vi.fn(),
        };
        vi.mocked(pty.spawn).mockReturnValue(mockPty as any);

        ptyManager.spawn('/root', 'nvim -p');

        onDataHandler?.('\x1b]11;?');
        expect(mockPty.write).not.toHaveBeenCalled();

        onDataHandler?.('\x1b\\');
        expect(mockPty.write).toHaveBeenCalledWith('\x1b]11;rgb:0000/0000/0000\x1b\\');
    });
});
