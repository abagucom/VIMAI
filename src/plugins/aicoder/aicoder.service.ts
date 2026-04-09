import { OllamaService, Message } from '../../core/ollama.service.js';
import { Attachment } from './aicoder.types.js';
import { ToolExecutor } from './aicoder.tools.js';
import { InstructionService } from './instruction.service.js';
import * as constants from './aicoder.constants.js';

export class AICoderService {
    private ollama: OllamaService;
    private instructions: InstructionService;

    constructor() {
        this.ollama = new OllamaService();
        this.instructions = new InstructionService();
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
        attachments: Attachment[]
    ): AsyncGenerator<string> {
        let currentMessages = [...messages];

        // Add tool system prompt
        currentMessages = [{ role: 'system', content: constants.CODER_TOOL_SYSTEM_PROMPT }, ...currentMessages];

        // Add instruction context
        const instructionCtx = await this.instructions.loadInstructions(cwd, attachments.map(a => a.path));
        if (instructionCtx) {
            currentMessages = [{ role: 'system', content: instructionCtx }, ...currentMessages];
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
            const stream = this.ollama.chatStream('model', currentMessages);

            for await (const chunk of stream) {
                yield chunk;
                fullAssistantResponse += chunk;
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

                yield `\n[Tool Executed: ${name}]\n`;
                continue; // Loop back for final assistant response
            }

            break; // Exit loop if no more tool calls
        }
    }
}
