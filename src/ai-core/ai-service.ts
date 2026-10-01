import { 
  streamSimple, 
  getModels, 
  getProviders,
  Model, 
  Api, 
  Message as PiMessage,
  Context,
  TextContent
} from '@earendil-works/vimai-ai';

// We map our simplified Message format to Vimai-AI's format
export interface Message {
  role: 'user' | 'assistant' | 'system';
  content: string | TextContent[];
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

/**
 * Portable logic for AI generation using Vimai-AI.
 */
export class AIService {
  private host: string;
  private customHeaders?: Record<string, string>;

  constructor(host: string = process.env.OPENAI_BASE_URL || 'https://api.openai.com/v1', headers?: Record<string, string>) {
    this.host = host;
    this.customHeaders = headers;
  }

  private resolveModel(modelName: string): Model<Api> | undefined {
    // Attempt to match model from all available providers
    const allModels = getProviders().flatMap((p: any) => getModels(p as any) as Model<Api>[]);
    // Find first matching model (vimai model names might be 'provider/model-id')
    let model = allModels.find(m => m.id === modelName || `${m.provider}/${m.id}` === modelName);
    
    // If not found in Vimai's registry, fall back to OpenAI-compatible model
    if (!model) {
      const baseUrl = process.env.OPENAI_BASE_URL || (this.host.includes('11434') ? 'https://api.openai.com/v1' : (this.host.endsWith('/v1') ? this.host : `${this.host}/v1`));
      return {
        id: modelName,
        name: modelName,
        api: 'openai-completions', // many servers are openai compatible
        provider: 'openai',
        baseUrl,
        reasoning: false,
        input: ['text', 'image'],
        cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 },
        contextWindow: 128000,
        maxTokens: 16384,
        headers: this.customHeaders
      } as Model<Api>;
    }

    if (process.env.OPENAI_BASE_URL && model.provider === 'openai') {
      model = { ...model, baseUrl: process.env.OPENAI_BASE_URL };
    }

    if (this.customHeaders) {
      model = { ...model, headers: { ...model.headers, ...this.customHeaders } };
    }

    return model;
  }

  async *chatStream(modelName: string, messages: Message[], think: boolean = false): AsyncGenerator<ChatStreamChunk> {
    const piModel = this.resolveModel(modelName);
    if (!piModel) {
      throw new Error(`Model not found: ${modelName}`);
    }

    // Convert our messages to Vimai's format
    const piMessages: PiMessage[] = [];
    let systemPrompt = '';

    for (const msg of messages) {
      if (msg.role === 'system') {
        systemPrompt += (typeof msg.content === 'string' ? msg.content : msg.content.map(c => c.type === 'text' ? c.text : '').join('\n')) + '\n';
        continue;
      }
      
      const content = typeof msg.content === 'string' ? msg.content : msg.content;
      
      if (msg.role === 'user') {
        piMessages.push({ role: 'user', content: content as any, timestamp: Date.now() });
      } else if (msg.role === 'assistant') {
        const textBlocks: TextContent[] = typeof content === 'string' ? [{ type: 'text', text: content }] : (content as TextContent[]);
        piMessages.push({
          role: 'assistant',
          content: textBlocks,
          api: piModel.api,
          provider: piModel.provider,
          model: piModel.id,
          usage: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, totalTokens: 0, cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, total: 0 } },
          stopReason: 'stop',
          timestamp: Date.now()
        });
      }
    }

    const context: Context = {
      systemPrompt: systemPrompt.trim(),
      messages: piMessages
    };

    const stream = streamSimple(piModel, context, {
      reasoning: think ? 'medium' : undefined
    });

    try {
      for await (const event of stream) {
        if (event.type === 'text_delta') {
          yield { content: event.delta };
        } else if (event.type === 'thinking_delta') {
          yield { thinking: event.delta };
        } else if (event.type === 'done') {
          yield {
            metadata: {
              model: event.message.model,
              done: true,
              done_reason: event.message.stopReason,
              prompt_eval_count: event.message.usage.input,
              eval_count: event.message.usage.output
            }
          };
        } else if (event.type === 'error') {
          throw new Error(event.error.errorMessage || 'Unknown AI Stream Error');
        }
      }
    } catch (error) {
      console.error('AI Interaction Error:', error);
      throw error;
    }
  }

  async listModels(): Promise<{ models: { name: string, model: string }[] }> {
    // Collect all models from vimai-ai
    const allProviders = getProviders();
    const models = allProviders.flatMap((p: any) => getModels(p as any));
    
    return {
      models: models.map(m => ({
        name: m.name || m.id,
        model: `${m.provider}/${m.id}`
      }))
    };
  }
}
