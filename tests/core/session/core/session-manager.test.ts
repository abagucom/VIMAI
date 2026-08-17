import { describe, expect, it } from 'vitest';
import { SessionManager, getLatestCompactionEntry } from '../../../../src/core/session/session-manager/core/session-manager.js';

describe('SessionManager', () => {
    it('creates inMemory session', () => {
        const sm = SessionManager.inMemory(process.cwd());
        expect(sm).toBeDefined();
        expect(sm.getCwd()).toBe(process.cwd());
        expect(sm.isPersisted()).toBe(false);
    });

    it('can append message', () => {
        const sm = SessionManager.inMemory(process.cwd());
        const id = sm.appendMessage({ role: 'user', content: 'hello', timestamp: Date.now() });
        expect(id).toBeDefined();

        const entry = sm.getEntry(id);
        expect(entry).toBeDefined();
        expect(entry?.type).toBe('message');

        const leaf = sm.getLeafId();
        expect(leaf).toBe(id);
    });

    it('stores and returns the latest session display name', () => {
        const sm = SessionManager.inMemory(process.cwd());

        sm.appendSessionInfo('Release Alpha');

        expect(sm.getSessionName()).toBe('Release Alpha');
    });

    it('appends helper entry types used by agent sessions', () => {
        const sm = SessionManager.inMemory(process.cwd());
        const messageId = sm.appendMessage({ role: 'user', content: 'hello', timestamp: Date.now() });

        sm.appendThinkingLevelChange('high');
        sm.appendModelChange('ollama', 'qwen3.5:9b');
        sm.appendCustomEntry('test-extension', { enabled: true });
        sm.appendCustomMessageEntry('test-extension', 'remember this', true, { source: 'test' });
        sm.appendLabelChange(messageId, 'Pinned');
        sm.appendCompaction('summary', messageId, 42);

        const entries = sm.getEntries();
        const contextMessages = sm.buildSessionContext().messages as Array<{ role: string; content?: unknown }>;

        expect(entries.some((entry) => entry.type === 'thinking_level_change')).toBe(true);
        expect(entries.some((entry) => entry.type === 'model_change')).toBe(true);
        expect(entries.some((entry) => entry.type === 'custom')).toBe(true);
        expect(entries.some((entry) => entry.type === 'custom_message')).toBe(true);
        expect(entries.some((entry) => entry.type === 'label')).toBe(true);
        expect(contextMessages.some((message) => message.content === 'remember this')).toBe(true);
        expect(getLatestCompactionEntry(entries)?.summary).toBe('summary');
    });
});
