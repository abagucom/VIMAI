import { OllamaService, Message } from '../../core/ollama.service.js';
import { Attachment } from './aicoder.types.js';

export class AICoderService {
    private ollama: OllamaService;

    constructor() {
        this.ollama = new OllamaService();
    }

    async *chat(messages: Message[], attachments: Attachment[]): AsyncGenerator<string> {
        let content = messages[messages.length - 1].content;
        if (attachments.length > 0) {
            const attachmentCtx = attachments.map(a => `[Context: ${a.path}]`).join('\n');
            content = `${attachmentCtx}\n\n${content}`;
        }

        const enrichedMessages = [...messages.slice(0, -1), { role: 'user', content }];
        
        yield* this.ollama.chatStream('model', enrichedMessages);
    }
}
