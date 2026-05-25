import { describe, expect, it } from 'vitest';
import { AgentSessionRuntime } from '../../src/core/agent-session-runtime.js';
import { SessionManager } from '../../src/core/session-manager.js';

describe('AgentSessionRuntime', () => {
    it('can be created', () => {
        const sm = SessionManager.inMemory(process.cwd());
        const runtime = new AgentSessionRuntime(sm);
        expect(runtime).toBeDefined();
        expect(runtime.cwd).toBe(process.cwd());
    });
});
