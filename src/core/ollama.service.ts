import { Ollama } from 'ollama';

export interface Message {
  role: 'user' | 'assistant' | 'system';
  content: string;
}

export interface ChatResponseMetadata {
  model?: string;
  created_at?: string;
  done?: boolean;
  done_reason?: string;
  total_duration?: number;
  load_duration?: number;
  prompt_eval_count?: number;
  prompt_eval_duration?: number;
  eval_count?: number;
  eval_duration?: number;
}

export interface ChatStreamChunk {
  content?: string;
  thinking?: string;
  metadata?: ChatResponseMetadata;
}

interface OllamaChatMessagePart {
  content?: string;
  thinking?: string;
}

interface OllamaChatPart extends Omit<ChatResponseMetadata, 'created_at'> {
  created_at?: string | Date;
  message?: OllamaChatMessagePart;
}

/**
 * Portable logic for Ollama interaction.
 * Can be reused in Angular web app without modification.
 */
export class OllamaService {
  private ollama: Ollama;

  constructor(host: string = 'http://localhost:11434', headers?: Record<string, string>) {
    if (headers && Object.keys(headers).length > 0) {
        const customFetch = async (input: RequestInfo | URL, init?: RequestInit) => {
            const fetchInit = init || {};
            fetchInit.headers = {
                ...fetchInit.headers,
                ...headers
            };
            return globalThis.fetch(input, fetchInit);
        };
        this.ollama = new Ollama({ host, fetch: customFetch });
    } else {
        this.ollama = new Ollama({ host });
    }
  }

  private static readMetadata(part: OllamaChatPart): ChatResponseMetadata | undefined {
    const metadata: ChatResponseMetadata = {
      ...(typeof part.model === 'string' ? { model: part.model } : {}),
      ...(typeof part.created_at === 'string'
        ? { created_at: part.created_at }
        : (part.created_at instanceof Date ? { created_at: part.created_at.toISOString() } : {})),
      ...(typeof part.done === 'boolean' ? { done: part.done } : {}),
      ...(typeof part.done_reason === 'string' ? { done_reason: part.done_reason } : {}),
      ...(typeof part.total_duration === 'number' ? { total_duration: part.total_duration } : {}),
      ...(typeof part.load_duration === 'number' ? { load_duration: part.load_duration } : {}),
      ...(typeof part.prompt_eval_count === 'number' ? { prompt_eval_count: part.prompt_eval_count } : {}),
      ...(typeof part.prompt_eval_duration === 'number' ? { prompt_eval_duration: part.prompt_eval_duration } : {}),
      ...(typeof part.eval_count === 'number' ? { eval_count: part.eval_count } : {}),
      ...(typeof part.eval_duration === 'number' ? { eval_duration: part.eval_duration } : {}),
    };

    return Object.keys(metadata).length > 0 ? metadata : undefined;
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
        const typedPart = part as unknown as OllamaChatPart;
        const content = typeof typedPart.message?.content === 'string' ? typedPart.message.content : '';
        const thinking = typeof typedPart.message?.thinking === 'string' ? typedPart.message.thinking : '';
        const metadata = OllamaService.readMetadata(typedPart);
        if (!content && !thinking && !metadata) {
          continue;
        }

        yield {
          ...(thinking ? { thinking } : {}),
          ...(content ? { content } : {}),
          ...(metadata ? { metadata } : {}),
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
