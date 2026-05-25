import { ChatStreamChunk, AIService, Message } from '../../src/core/ai.service.js';
import { Attachment } from './aicoder.types.js';
import { ToolExecutor } from './tools/index.js';
import { InstructionService } from './instruction.service.js';
import * as constants from './aicoder.constants.js';
import { Skill, formatSkillsForPrompt } from '../../src/core/skills.js';
import { getRuntime } from '../../src/core/history-memory.js';
import { ModelRegistry } from '../../src/core/model-registry.js';

const DEFAULT_AICODER_ENDPOINT = 'http://127.0.0.1:11434/api/generate';

export interface AICoderRuntimeConfig {
    endpoint: string;
    model: string;
    useThinkingModel: boolean;
    steeringMode?: 'all' | 'one-at-a-time';
}

export class AICoderService {
    private ollama: AIService;
    private instructions: InstructionService;
    private host: string;
    private modelRegistry?: ModelRegistry;

    constructor(endpoint: string = DEFAULT_AICODER_ENDPOINT, modelRegistry?: ModelRegistry) {
        this.host = AICoderService.resolveHost(endpoint);
        this.ollama = new AIService(this.host);
        this.instructions = new InstructionService();
        this.modelRegistry = modelRegistry;
    }

    setModelRegistry(modelRegistry: ModelRegistry): void {
        this.modelRegistry = modelRegistry;
    }

    private static resolveHost(endpoint: string): string {
        try {
            const url = new URL(endpoint);
            return `${url.protocol}//${url.host}`;
        } catch {
            return 'http://127.0.0.1:11434';
        }
    }

    private headersString: string = '{}';

    setEndpoint(endpoint: string, headers?: Record<string, string>): void {
        const nextHost = AICoderService.resolveHost(endpoint);
        const nextHeadersString = JSON.stringify(headers || {});
        
        if (nextHost === this.host && nextHeadersString === this.headersString) {
            return;
        }

        this.host = nextHost;
        this.headersString = nextHeadersString;
        this.ollama = new AIService(this.host, headers);
    }

    async listModels(endpoint: string): Promise<string[]> {
        this.setEndpoint(endpoint);
        let ollamaModels: string[] = [];
        try {
            const response = await this.ollama.listModels();
            if (response && Array.isArray(response.models)) {
                ollamaModels = response.models
                    .map(model => typeof model?.name === 'string' ? model.name : '')
                    .filter(Boolean);
            }
        } catch (e) {
            // Ignore ollama connection error when listing
        }

        let registryModels: string[] = [];
        if (this.modelRegistry) {
            registryModels = this.modelRegistry.getAvailable().map(m => m.id);
        }

        return Array.from(new Set([...ollamaModels, ...registryModels]));
    }

    private getLastUserMessageIndex(messages: Message[]): number {
        for (let index = messages.length - 1; index >= 0; index -= 1) {
            if (messages[index].role === 'user') {
                return index;
            }
        }

        return -1;
    }

    async *chat(
        cwd: string,
        messages: Message[],
        attachments: Attachment[],
        runtimeConfig: AICoderRuntimeConfig = {
            endpoint: DEFAULT_AICODER_ENDPOINT,
            model: 'model',
            useThinkingModel: true,
        },
        skills: Skill[] = [],
        headers?: Record<string, string>,
        options?: { getSteeringMessages?: () => { id: string, content: string }[] }
    ): AsyncGenerator<ChatStreamChunk> {
        const runtime = getRuntime();
        const agentSession = runtime.agentSession;
        if (!agentSession) {
            throw new Error("AgentSession is not initialized");
        }

        const queue: (ChatStreamChunk | { done: true })[] = [];
        let resolveQueue: (() => void) | null = null;
        const push = (item: ChatStreamChunk | { done: true }) => {
            queue.push(item);
            if (resolveQueue) {
                resolveQueue();
                resolveQueue = null;
            }
        };

        let lastMessageContentLength = 0;

        const unsubscribe = agentSession.subscribe((event) => {
            switch (event.type) {
                case 'message_update':
                    if (event.message.role === 'assistant' && event.message.content.length > 0) {
                        const contentBlocks = event.message.content;
                        const lastBlock = contentBlocks[contentBlocks.length - 1];
                        if (lastBlock.type === 'text') {
                            const newContent = lastBlock.text.slice(lastMessageContentLength);
                            if (newContent.length > 0) {
                                push({ content: newContent });
                                lastMessageContentLength = lastBlock.text.length;
                            }
                        }
                    }
                    break;
                case 'message_end':
                    if (event.message.role === 'assistant') {
                        lastMessageContentLength = 0; // Reset for next assistant message in loop
                    }
                    break;
                case 'tool_execution_start':
                    push({ content: `\n[Tool Executing: ${event.toolCallId}]\n` });
                    break;
                case 'tool_execution_end':
                    push({ content: `\n[Tool Executed: ${event.toolCallId}]\n` });
                    break;
                case 'agent_end':
                    push({ done: true });
                    break;
            }
        });

        // Add attachment context if any
        let promptText = "";
        const lastUserMsg = messages[this.getLastUserMessageIndex(messages)];
        if (lastUserMsg) {
            promptText = lastUserMsg.content as string;
            const textAttachments = attachments.filter(a => a.type !== 'image');
            if (textAttachments.length > 0) {
                const attachmentCtx = textAttachments.map(a => `[Context File: ${a.path}]`).join('\n');
                promptText = `${attachmentCtx}\n\n${promptText}`;
            }
        } else {
            promptText = "Continue";
        }

        agentSession.prompt(promptText).catch((err: any) => {
            push({ content: `\nError: ${err.message || err}\n` });
            push({ done: true });
        });

        try {
            while (true) {
                if (queue.length > 0) {
                    const item = queue.shift()!;
                    if ('done' in item) break;
                    yield item as ChatStreamChunk;
                } else {
                    await new Promise<void>(resolve => { resolveQueue = resolve; });
                }
            }
        } finally {
            unsubscribe();
        }
    }
}
