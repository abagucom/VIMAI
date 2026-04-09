import { Ollama } from 'ollama';

export interface Message {
  role: 'user' | 'assistant' | 'system';
  content: string;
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

  async *chatStream(model: string, messages: Message[]) {
    try {
      const response = await this.ollama.chat({
        model,
        messages,
        stream: true,
      });

      for await (const part of response) {
        yield part.message.content;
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
