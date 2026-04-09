import { OllamaService, Message } from '../../core/ollama.service.js';
import { Attachment } from './aicoder.types.js';
import { ToolExecutor, TOOL_DEFINITIONS } from './aicoder.tools.js';
import { InstructionService } from './instruction.service.js';

export class AICoderService {
    private ollama: OllamaService;
    private instructions: InstructionService;

    constructor() {
        this.ollama = new OllamaService();
        this.instructions = new InstructionService();
    }

    async *chat(
        cwd: string,
        messages: Message[], 
        attachments: Attachment[]
    ): AsyncGenerator<string> {
        let currentMessages = [...messages];
        
        // Add instruction context
        const instructionCtx = await this.instructions.loadInstructions(cwd, attachments.map(a => a.path));
        if (instructionCtx) {
            currentMessages = [{ role: 'system', content: instructionCtx }, ...currentMessages];
        }

        // Add attachment context
        if (attachments.length > 0) {
            const attachmentCtx = attachments.map(a => `[Context File: ${a.path}]`).join('\n');
            const lastMsg = currentMessages[currentMessages.length - 1];
            currentMessages[currentMessages.length - 1] = { 
                ...lastMsg, 
                content: `${attachmentCtx}\n\n${lastMsg.content}` 
            };
        }

        while (true) {
            let fullAssistantResponse = '';
            let toolCalls: any[] = [];

            const stream = this.ollama.chatStream('model', currentMessages);
            
            for await (const chunk of stream) {
                yield chunk;
                fullAssistantResponse += chunk;
            }

            // In a real implementation, we'd check for 'tool_calls' in the response.
            // For now, we use a simple heuristic to simulate it for tests.
            if (fullAssistantResponse.includes('TOOL_CALL:')) {
                const toolCallMatch = fullAssistantResponse.match(/TOOL_CALL: (\w+)\((.*)\)/);
                if (toolCallMatch) {
                    const [_, name, argsStr] = toolCallMatch;
                    const args = JSON.parse(argsStr || '{}');
                    
                    const result = await ToolExecutor.execute(name, args);
                    currentMessages.push({ role: 'assistant', content: fullAssistantResponse, tool_calls: [{ function: { name, arguments: argsStr } }] } as any);
                    currentMessages.push({ role: 'tool', tool_name: name, content: result } as any);
                    
                    yield `\n[Tool Executed: ${name} -> ${result}]\n`;
                    continue; // Loop back for final assistant response
                }
            }

            break; // Exit loop if no more tool calls
        }
    }
}
