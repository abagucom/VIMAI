import { ChatStreamChunk, OllamaService, Message } from '../../src/core/ollama.service.js';
import { Attachment } from './aicoder.types.js';
import { ToolExecutor } from './aicoder.tools.js';
import { InstructionService } from './instruction.service.js';
import * as constants from './aicoder.constants.js';
import { Skill, formatSkillsForPrompt } from '../../src/core/skills.js';

const DEFAULT_AICODER_ENDPOINT = 'http://127.0.0.1:11434/api/generate';

export interface AICoderRuntimeConfig {
    endpoint: string;
    model: string;
    useThinkingModel: boolean;
}

export class AICoderService {
    private ollama: OllamaService;
    private instructions: InstructionService;
    private host: string;

    constructor(endpoint: string = DEFAULT_AICODER_ENDPOINT) {
        this.host = AICoderService.resolveHost(endpoint);
        this.ollama = new OllamaService(this.host);
        this.instructions = new InstructionService();
    }

    private static resolveHost(endpoint: string): string {
        try {
            const url = new URL(endpoint);
            return `${url.protocol}//${url.host}`;
        } catch {
            return 'http://127.0.0.1:11434';
        }
    }

    setEndpoint(endpoint: string): void {
        const nextHost = AICoderService.resolveHost(endpoint);
        if (nextHost === this.host) {
            return;
        }

        this.host = nextHost;
        this.ollama = new OllamaService(this.host);
    }

    async listModels(endpoint: string): Promise<string[]> {
        this.setEndpoint(endpoint);
        const response = await this.ollama.listModels();
        if (!response || !Array.isArray(response.models)) {
            return [];
        }

        return response.models
            .map(model => typeof model?.name === 'string' ? model.name : '')
            .filter(Boolean);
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
    ): AsyncGenerator<ChatStreamChunk> {
        this.setEndpoint(runtimeConfig.endpoint);
        let currentMessages = messages.map(message => ({
            role: message.role,
            content: message.content,
        }));

        // Add tool system prompt
        currentMessages = [{ role: 'system', content: constants.CODER_TOOL_SYSTEM_PROMPT }, ...currentMessages];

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
            const attachmentCtx = attachments.map(a => `[Context File: ${a.path}]`).join('\n');
            const lastMsgIdx = this.getLastUserMessageIndex(currentMessages);
            if (lastMsgIdx !== -1) {
                currentMessages[lastMsgIdx] = {
                    ...currentMessages[lastMsgIdx],
                    content: `${attachmentCtx}\n\n${currentMessages[lastMsgIdx].content}`
                };
            }
        }

        while (true) {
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
