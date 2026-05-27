import { randomUUID } from 'node:crypto';
import { mkdir, rm } from 'node:fs/promises';
import { join } from 'node:path';
import type { AssistantMessage, UserMessage } from '@earendil-works/vimai-ai';
import { SessionManager } from '../../src/core/session-manager.js';

const TEST_ASSISTANT_USAGE = {
	input: 0,
	output: 0,
	cacheRead: 0,
	cacheWrite: 0,
	totalTokens: 0,
	cost: {
		input: 0,
		output: 0,
		cacheRead: 0,
		cacheWrite: 0,
		total: 0,
	},
} as const;

export interface TestConversationTurn {
	user: string;
	assistant: string;
}

export interface AgentModeHarness {
	baseDir: string;
	cwd: string;
	sessionDir: string;
	resolve: (...segments: string[]) => string;
	cleanup: () => Promise<void>;
	createPersistedSession: (turns?: TestConversationTurn[]) => SessionManager;
}

function createUserMessage(content: string, timestamp: number): UserMessage {
	return {
		role: 'user',
		content,
		timestamp,
	};
}

function createAssistantMessage(content: string, timestamp: number): AssistantMessage {
	return {
		role: 'assistant',
		content: [{ type: 'text', text: content }],
		api: 'openai-responses',
		provider: 'openai',
		model: 'test-model',
		usage: TEST_ASSISTANT_USAGE,
		stopReason: 'stop',
		timestamp,
	};
}

export async function createAgentModeHarness(name: string): Promise<AgentModeHarness> {
	const baseDir = join(process.cwd(), 'temp', 'agent-mode-harness', `${name}-${randomUUID()}`);
	const cwd = join(baseDir, 'workspace');
	const sessionDir = join(baseDir, 'sessions');
	await mkdir(cwd, { recursive: true });
	await mkdir(sessionDir, { recursive: true });

	return {
		baseDir,
		cwd,
		sessionDir,
		resolve: (...segments: string[]) => join(cwd, ...segments),
		cleanup: () => rm(baseDir, { recursive: true, force: true }),
		createPersistedSession: (turns: TestConversationTurn[] = [{ user: 'hello', assistant: 'world' }]) => {
			const sessionManager = SessionManager.create(cwd, sessionDir);
			for (let index = 0; index < turns.length; index += 1) {
				const turn = turns[index];
				const timestamp = Date.now() + index * 10;
				sessionManager.appendMessage(createUserMessage(turn.user, timestamp));
				sessionManager.appendMessage(createAssistantMessage(turn.assistant, timestamp + 1));
			}
			return sessionManager;
		},
	};
}