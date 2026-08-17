import { basename, join } from 'node:path';
import { mkdir, writeFile } from 'node:fs/promises';
import { describe, expect, it } from 'vitest';
import { AgentSessionRuntime } from '../../../../src/core/session/agent-session/core/agent-session-runtime.js';
import { SessionManager } from '../../../../src/core/session/session-manager/core/session-manager.js';
import { createSyntheticSourceInfo } from '../../../../src/core/system/services/diagnostics/part1/source-info.js';
import { createAgentModeHarness } from '../../../infra/support/harness/agent-mode-harness.js';

describe('AgentSessionRuntime', () => {
    it('can be created', () => {
        const sm = SessionManager.inMemory(process.cwd());
        const runtime = AgentSessionRuntime.createLegacy(sm);
        expect(runtime).toBeDefined();
        expect(runtime.cwd).toBe(process.cwd());
    });

    it('propagates skills and prompt templates into the live agent session', () => {
        const sm = SessionManager.inMemory(process.cwd());
        const runtime = AgentSessionRuntime.createLegacy(sm);
        const tempDir = `${process.cwd()}/temp`;

        runtime.setResources({
            skills: [{
                name: 'review',
                description: 'Review code changes',
                filePath: `${tempDir}/review.md`,
                baseDir: tempDir,
                disableModelInvocation: false,
                sourceInfo: createSyntheticSourceInfo(`${tempDir}/review.md`, { source: 'test', baseDir: tempDir }),
            }],
            promptTemplates: [{
                name: 'plan',
                description: 'Plan a change',
                content: 'Plan this task',
                filePath: `${tempDir}/plan.md`,
                sourceInfo: createSyntheticSourceInfo(`${tempDir}/plan.md`, { source: 'test', baseDir: tempDir }),
            }],
        });

        expect(runtime.agentSession?.resourceLoader.getSkills().skills.map(skill => skill.name)).toEqual(['review']);
        expect(runtime.agentSession?.promptTemplates.map(template => template.name)).toEqual(['plan']);
    });

    it('uses the core tool registry for legacy runtime tool execution', async () => {
        const sm = SessionManager.inMemory(process.cwd());
        const runtime = AgentSessionRuntime.createLegacy(sm);
        const tempDir = join(process.cwd(), 'temp', 'legacy-runtime-tools');
        const filePath = join(tempDir, 'runtime.txt');
        await mkdir(tempDir, { recursive: true });
        await writeFile(filePath, 'alpha\n', 'utf-8');

        expect(runtime.agentSession.getAllTools().map((tool) => tool.name)).toEqual(
            expect.arrayContaining(['read', 'bash', 'edit', 'write', 'grep', 'find', 'ls']),
        );

        const editTool = runtime.agentSession.getToolDefinition('edit');
        if (!editTool) {
            throw new Error('Missing edit tool definition');
        }

        const result = await editTool.execute('legacy-runtime-edit', {
            path: filePath,
            edits: [{ oldText: 'alpha', newText: 'beta' }],
        }, undefined, undefined, undefined as never);

        const textBlock = result.content.find((content) => content.type === 'text');
        expect(textBlock?.type).toBe('text');
        if (!textBlock || textBlock.type !== 'text') {
            throw new Error('Missing text result block');
        }
        expect(textBlock.text).toContain('Successfully replaced 1 block(s)');
        expect(result.details).toMatchObject({
            diff: expect.stringContaining('alpha'),
            patch: expect.stringContaining('@@'),
            firstChangedLine: 1,
        });
    });

    it('switches to a persisted legacy session file', async () => {
        const harness = await createAgentModeHarness('runtime-switch');
        try {
            const targetSession = harness.createPersistedSession([{ user: 'switch me', assistant: 'done' }]);
            const targetSessionFile = targetSession.getSessionFile();
            if (!targetSessionFile) {
                throw new Error('Missing target session file');
            }

            const runtime = AgentSessionRuntime.createLegacy(SessionManager.inMemory(harness.cwd));
            await runtime.switchSession(targetSessionFile);

            expect(runtime.sessionManager.getSessionFile()).toBe(targetSessionFile);
            expect(runtime.sessionManager.getHeader()?.cwd).toBe(harness.cwd);
        } finally {
            await harness.cleanup();
        }
    });

    it('creates a new legacy session file with the parent session recorded', async () => {
        const harness = await createAgentModeHarness('runtime-new');
        try {
            const sessionManager = harness.createPersistedSession([{ user: 'parent', assistant: 'child' }]);
            const previousSessionFile = sessionManager.getSessionFile();
            if (!previousSessionFile) {
                throw new Error('Missing parent session file');
            }

            const runtime = AgentSessionRuntime.createLegacy(sessionManager);
            await runtime.newSession({ parentSession: previousSessionFile });

            expect(runtime.sessionManager.getSessionFile()).not.toBe(previousSessionFile);
            expect(runtime.sessionManager.getHeader()?.parentSession).toBe(previousSessionFile);
        } finally {
            await harness.cleanup();
        }
    });

    it('forks a legacy session before a user entry and returns the selected text', async () => {
        const harness = await createAgentModeHarness('runtime-fork');
        try {
            const sessionManager = harness.createPersistedSession([{ user: 'fork target', assistant: 'ack' }]);
            const previousSessionFile = sessionManager.getSessionFile();
            const runtime = AgentSessionRuntime.createLegacy(sessionManager);
            const userEntry = runtime.sessionManager
                .getBranch()
                .find((entry) => entry.type === 'message' && entry.message.role === 'user');
            if (!userEntry || !previousSessionFile) {
                throw new Error('Missing user entry or previous session file');
            }

            const result = await runtime.fork(userEntry.id, 'before');

            expect(result.cancelled).toBe(false);
            expect(result.selectedText).toBe('fork target');
            expect(runtime.sessionManager.getSessionFile()).not.toBe(previousSessionFile);
            expect(runtime.sessionManager.getHeader()?.parentSession).toBe(previousSessionFile);
        } finally {
            await harness.cleanup();
        }
    });

    it('imports a legacy session into the current session directory', async () => {
        const targetHarness = await createAgentModeHarness('runtime-import-target');
        const sourceHarness = await createAgentModeHarness('runtime-import-source');
        try {
            const targetSession = targetHarness.createPersistedSession([{ user: 'local', assistant: 'ready' }]);
            const sourceSession = sourceHarness.createPersistedSession([{ user: 'import me', assistant: 'done' }]);
            const sourceSessionFile = sourceSession.getSessionFile();
            if (!sourceSessionFile) {
                throw new Error('Missing source session file');
            }

            const runtime = AgentSessionRuntime.createLegacy(targetSession);
            await runtime.importFromJsonl(sourceSessionFile);

            expect(runtime.sessionManager.getSessionFile()).toBe(
                join(targetHarness.sessionDir, basename(sourceSessionFile)),
            );
        } finally {
            await targetHarness.cleanup();
            await sourceHarness.cleanup();
        }
    });
});
