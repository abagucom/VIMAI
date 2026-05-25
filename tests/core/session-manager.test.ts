import { describe, expect, it } from 'vitest';
import { SessionManager } from '../../src/core/session-manager.js';

describe('SessionManager', () => {
    it('creates inMemory session', () => {
        const sm = SessionManager.inMemory(process.cwd());
        expect(sm).toBeDefined();
        expect(sm.getCwd()).toBe(process.cwd());
        expect(sm.isPersisted()).toBe(false);
    });

    it('can append message', () => {
        const sm = SessionManager.inMemory(process.cwd());
        const id = sm.appendMessage({ role: 'user', content: 'hello' });
        expect(id).toBeDefined();
        
        const entry = sm.getEntry(id);
        expect(entry).toBeDefined();
        expect(entry?.type).toBe('message');
        
        const leaf = sm.getLeafId();
        expect(leaf).toBe(id);
    });
});
