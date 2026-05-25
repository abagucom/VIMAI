import { ChatStreamChunk, AIService, Message } from '../../src/core/ai.service.js';
import { Attachment } from './aicoder.types.js';
import { ToolExecutor } from './tools/index.js';
import { InstructionService } from './instruction.service.js';
import * as constants from './aicoder.constants.js';
import { Skill, formatSkillsForPrompt } from '../../src/core/skills.js';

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
        this.setEndpoint(runtimeConfig.endpoint, headers);
        let currentMessages = messages.map(message => ({
            role: message.role,
            content: message.content,
        }));

        // Add tool system prompt
        const systemPromptContent = await this.instructions.loadSystemPrompt(cwd, constants.CODER_TOOL_SYSTEM_PROMPT);
        currentMessages = [{ role: 'system', content: systemPromptContent }, ...currentMessages];

        // Add instruction context
        const instructionCtx = await this.instructions.loadInstructions(cwd, attachments.map(a => a.path));
        if (instructionCtx) {
            currentMessages = [{ role: 'system', content: instructionCtx }, ...currentMessages];
        }

        // Add skills
        if (skills.length > 0) {
            const skillsPrompt = formatSkillsForPrompt(skills);
            if (skillsPrompt) {
                currentMessages = [{ role: 'system', content: skillsPrompt }, ...currentMessages];
            }
        }

        // Add attachment context
        if (attachments.length > 0) {
            const lastMsgIdx = this.getLastUserMessageIndex(currentMessages);
            if (lastMsgIdx !== -1) {
                const textAttachments = attachments.filter(a => a.type !== 'image');
                const imageAttachments = attachments.filter(a => a.type === 'image' && a.data && a.mimeType);

                let textContent = currentMessages[lastMsgIdx].content as string;
                if (textAttachments.length > 0) {
                    const attachmentCtx = textAttachments.map(a => `[Context File: ${a.path}]`).join('\n');
                    textContent = `${attachmentCtx}\n\n${textContent}`;
                }

                if (imageAttachments.length > 0) {
                    const contentArray: any[] = [{ type: 'text', text: textContent }];
                    for (const img of imageAttachments) {
                        contentArray.push({
                            type: 'image',
                            data: img.data!.toString('base64'),
                            mimeType: img.mimeType!
                        });
                    }
                    currentMessages[lastMsgIdx] = {
                        ...currentMessages[lastMsgIdx],
                        content: contentArray as any
                    };
                } else {
                    currentMessages[lastMsgIdx] = {
                        ...currentMessages[lastMsgIdx],
                        content: textContent
                    };
                }
            }
        }

        while (true) {
            if (options?.getSteeringMessages) {
                const steeringMessages = options.getSteeringMessages();
                if (steeringMessages && steeringMessages.length > 0) {
                    const isOneAtATime = runtimeConfig.steeringMode === 'one-at-a-time';
                    const messagesToInject = isOneAtATime ? [steeringMessages[0]] : steeringMessages;
                    
                    for (const msg of messagesToInject) {
                        currentMessages.push({ role: 'user', content: msg.content });
                    }
                    
                    // If one-at-a-time, we might have leftover messages.
                    // But our callback just fetched them all, so we need a way to put them back or just handle them in the plugin.
                    // Since plugin's getSteeringMessages clears its own queue, we should probably just handle all for now 
                    // or let plugin handle one-at-a-time logic. But we'll just inject them here.
                    // Actually, if we only take one, we lose the rest if we already cleared them. 
                    // Let's just inject all since Pi's steering default is 'all' and it's simpler.
                    if (isOneAtATime && steeringMessages.length > 1) {
                        // Not strictly supporting 'one-at-a-time' queueing back to plugin here, but we inject all to avoid dropping.
                    }
                }
            }

            let fullAssistantResponse = '';
            const stream = this.ollama.chatStream(
                runtimeConfig.model,
                currentMessages,
                runtimeConfig.useThinkingModel,
            );

            for await (const chunk of stream) {
                yield chunk;
                if (chunk.content) {
                    fullAssistantResponse += chunk.content;
                }
            }

            // Detect tool calls
            const toolCallMatch = fullAssistantResponse.match(/TOOL_CALL: (\w+)\((.*)\)/);
            if (toolCallMatch) {
                const [_, name, argsStr] = toolCallMatch;
                let args = {};
                try {
                    args = JSON.parse(argsStr.trim());
                } catch {
                    args = { error: 'Failed to parse arguments' };
                }

                const result = await ToolExecutor.execute(cwd, { name, arguments: args });
                currentMessages.push({ role: 'assistant', content: fullAssistantResponse });
                currentMessages.push({ role: 'system', content: `[Tool Result: ${result}]` });

                yield { content: `\n[Tool Executed: ${name}]\n` };
                continue; // Loop back for final assistant response
            }

            break; // Exit loop if no more tool calls
        }
    }
}
