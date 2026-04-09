import { describe, it, expect, vi, beforeEach } from 'vitest';
import { NeovimService } from '../../../src/core/neovim.service';
import { EventEmitter } from 'events';

describe('NeovimService', () => {
    let service: NeovimService;
    let mockPty: any;

    beforeEach(() => {
        mockPty = new EventEmitter();
        mockPty.write = vi.fn();
        service = new NeovimService(mockPty);
    });

    it('sendInput writes to pty', () => {
        service.sendInput('ihello\x1b');
        expect(mockPty.write).toHaveBeenCalledWith('ihello\x1b');
    });

    it('command executes nvim command', () => {
        service.command('w');
        expect(mockPty.write).toHaveBeenCalledWith('\x1b:w\r');
    });

    it('openFile sends correct sequence', () => {
        service.openFile('/path/to/file.ts');
        expect(mockPty.write).toHaveBeenCalledWith(expect.stringContaining('edit'));
        expect(mockPty.write).toHaveBeenCalledWith(expect.stringContaining('/path/to/file.ts'));
    });
});
