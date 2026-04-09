import { describe, it, expect, vi, beforeEach } from 'vitest';
import { PtyManager } from '../../../src/core/pty.manager';

describe('PtyManager', () => {
    let ptyManager: PtyManager;

    beforeEach(() => {
        ptyManager = new PtyManager();
    });

    it('spawn creates a session', () => {
        const session = ptyManager.spawnSession('bash', [], '/root');
        expect(session).toBeDefined();
        expect(session.id).toBeDefined();
    });

    it('write sends data to pty', () => {
        const session = ptyManager.spawnSession('bash', [], '/root');
        const writeSpy = vi.spyOn(session.pty, 'write');
        
        ptyManager.write(session.id, 'ls\r');
        expect(writeSpy).toHaveBeenCalledWith('ls\r');
    });

    it('kill terminates pty', () => {
        const session = ptyManager.spawnSession('bash', [], '/root');
        const killSpy = vi.spyOn(session.pty, 'kill');
        
        ptyManager.kill(session.id);
        expect(killSpy).toHaveBeenCalled();
        expect(ptyManager.getSession(session.id)).toBeUndefined();
    });
});
