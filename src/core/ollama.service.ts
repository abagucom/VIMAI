import { Ollama } from 'ollama';

export interface Message {
  role: 'user' | 'assistant' | 'system';
  content: string;
}

export interface ChatStreamChunk {
  content?: string;
  thinking?: string;
}

/**
 * Portable logic for Ollama interaction.
 * Can be reused in Angular web app without modification.
 */
export class OllamaService {
  private ollama: Ollama;

  constructor(host: string = 'http://localhost:11434') {
    this.ollama = new Ollama({ host });
  }

  async *chatStream(model: string, messages: Message[], think: boolean = false): AsyncGenerator<ChatStreamChunk> {
    try {
      const response = await this.ollama.chat({
        model,
        messages,
        stream: true,
        think,
      });

      for await (const part of response) {
        const content = typeof part.message.content === 'string' ? part.message.content : '';
        const thinking = typeof part.message.thinking === 'string' ? part.message.thinking : '';
        if (!content && !thinking) {
          continue;
        }

        yield {
          ...(thinking ? { thinking } : {}),
          ...(content ? { content } : {}),
        };
      }
    } catch (error) {
      console.error('Ollama Interaction Error:', error);
      throw error;
    }
  }

  async listModels() {
    return await this.ollama.list();
  }
}
