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

            // In a real implementation with Ollama tool support, we'd pass tools here.
            // For now, we simulate the stream.
            const stream = this.ollama.chatStream('model', currentMessages);
            
            for await (const chunk of stream) {
                // If the model supports tool calls, it would yield them here.
                // Since our mock OllamaService probably doesn't, we'll assume normal text for now
                // but structure it for future tool support.
                yield chunk;
                fullAssistantResponse += chunk;
            }

            // Check for tool calls in fullAssistantResponse (e.g. if it's JSON or special markers)
            // For this migration, we'll assume the model might return a tool call.
            // In a real scenario, Ollama's API would have a 'tool_calls' field.
            
            // Mocking tool call detection for demonstration:
            if (fullAssistantResponse.includes('TOOL_CALL:')) {
                // Extract tool call, execute it, and continue loop
                // ...
            }

            break; // Exit loop if no more tool calls
        }
    }
}
