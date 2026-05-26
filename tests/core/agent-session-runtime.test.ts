import { describe, expect, it } from 'vitest';
import { AgentSessionRuntime } from '../../src/core/agent-session-runtime.js';
import { SessionManager } from '../../src/core/session-manager.js';
import { createSyntheticSourceInfo } from '../../src/core/source-info.js';

describe('AgentSessionRuntime', () => {
    it('can be created', () => {
        const sm = SessionManager.inMemory(process.cwd());
        const runtime = new AgentSessionRuntime(sm);
        expect(runtime).toBeDefined();
        expect(runtime.cwd).toBe(process.cwd());
    });

    it('propagates skills and prompt templates into the live agent session', () => {
        const sm = SessionManager.inMemory(process.cwd());
        const runtime = new AgentSessionRuntime(sm);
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
});
