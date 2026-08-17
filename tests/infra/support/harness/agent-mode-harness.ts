import { randomUUID } from 'node:crypto';
import { mkdir, rm } from 'node:fs/promises';
import { join } from 'node:path';
import type { AssistantMessage, UserMessage } from '@earendil-works/vimai-ai';
import type { TUI } from '@earendil-works/vimai-tui';
import { AgentSessionRuntime } from '../../../../src/core/session/agent-session/core/agent-session-runtime.js';
import type { ToolDefinition } from '../../../../src/core/plugins/extensions/types/core/types.js';
import { SessionManager } from '../../../../src/core/session/session-manager/core/session-manager.js';
import type { ToolName } from '../../../../src/core/ai/model-registry/providers/index.js';
import { ToolExecutionComponent, type ToolExecutionOptions } from '../../../../src/modes/interactive/components/view/tools/tool-execution.js';
import { initTheme } from '../../../../src/modes/interactive/theme/core/theme.js';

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

export interface CreateLegacyRuntimeOptions {
	turns?: TestConversationTurn[];
	persisted?: boolean;
}

export interface ToolExecutionResultBlock {
	type: string;
	text?: string;
	data?: string;
	mimeType?: string;
}

export interface RenderToolExecutionOptions {
	toolName: ToolName;
	args: object;
	toolCallId?: string;
	componentOptions?: ToolExecutionOptions;
	toolDefinition?: ToolDefinition<any, any>;
	executionStarted?: boolean;
	argsComplete?: boolean;
	expanded?: boolean;
	result?: {
		content: ToolExecutionResultBlock[];
		details?: object;
		isError: boolean;
	};
	isPartial?: boolean;
	width?: number;
}

export interface RenderedToolExecution {
	component: ToolExecutionComponent;
	lines: string[];
	text: string;
}

export interface AgentModeHarness {
	baseDir: string;
	cwd: string;
	sessionDir: string;
	resolve: (...segments: string[]) => string;
	cleanup: () => Promise<void>;
	createPersistedSession: (turns?: TestConversationTurn[]) => SessionManager;
	createLegacyRuntime: (options?: CreateLegacyRuntimeOptions) => AgentSessionRuntime;
	renderToolExecution: (options: RenderToolExecutionOptions) => RenderedToolExecution;
}

const DEFAULT_TURNS: TestConversationTurn[] = [{ user: 'hello', assistant: 'world' }];
const ANSI_ESCAPE_PATTERN = /\u001b\[[0-9;]*m/g;

type RenderOnlyTui = Pick<TUI, 'requestRender'>;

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

function appendTurns(sessionManager: SessionManager, turns: TestConversationTurn[]): void {
	for (let index = 0; index < turns.length; index += 1) {
		const turn = turns[index];
		const timestamp = Date.now() + index * 10;
		sessionManager.appendMessage(createUserMessage(turn.user, timestamp));
		sessionManager.appendMessage(createAssistantMessage(turn.assistant, timestamp + 1));
	}
}

function createRenderOnlyTui(): RenderOnlyTui {
	return {
		requestRender: () => undefined,
	};
}

function stripAnsi(text: string): string {
	return text.replace(ANSI_ESCAPE_PATTERN, '');
}

export async function createAgentModeHarness(name: string): Promise<AgentModeHarness> {
	const baseDir = join(process.cwd(), 'temp', 'agent-mode-harness', `${name}-${randomUUID()}`);
	const cwd = join(baseDir, 'workspace');
	const sessionDir = join(baseDir, 'sessions');
	await mkdir(cwd, { recursive: true });
	await mkdir(sessionDir, { recursive: true });
	const createPersistedSession = (turns: TestConversationTurn[] = DEFAULT_TURNS): SessionManager => {
		const sessionManager = SessionManager.create(cwd, sessionDir);
		appendTurns(sessionManager, turns);
		return sessionManager;
	};
	const createLegacyRuntime = (options: CreateLegacyRuntimeOptions = {}): AgentSessionRuntime => {
		const turns = options.turns ?? DEFAULT_TURNS;
		const sessionManager = options.persisted ? createPersistedSession(turns) : SessionManager.inMemory(cwd);
		if (!options.persisted) {
			appendTurns(sessionManager, turns);
		}
		return AgentSessionRuntime.createLegacy(sessionManager);
	};
	const renderToolExecution = (options: RenderToolExecutionOptions): RenderedToolExecution => {
		initTheme(undefined, false);
		const component = new ToolExecutionComponent(
			options.toolName,
			options.toolCallId ?? `${options.toolName}-call`,
			options.args,
			options.componentOptions,
			options.toolDefinition,
			createRenderOnlyTui() as TUI,
			cwd,
		);

		if (options.executionStarted) {
			component.markExecutionStarted();
		}
		if (options.argsComplete) {
			component.setArgsComplete();
		}
		if (options.result) {
			component.updateResult(options.result, options.isPartial);
		}
		if (options.expanded) {
			component.setExpanded(true);
		}

		const lines = component.render(options.width ?? 120);
		return {
			component,
			lines,
			text: stripAnsi(lines.join('\n')),
		};
	};

	return {
		baseDir,
		cwd,
		sessionDir,
		resolve: (...segments: string[]) => join(cwd, ...segments),
		cleanup: () => rm(baseDir, { recursive: true, force: true }),
		createPersistedSession,
		createLegacyRuntime,
		renderToolExecution,
	};
}