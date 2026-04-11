import { beforeEach, describe, expect, it, vi } from 'vitest';
import { OllamaService } from '../../src/core/ollama.service.js';
import { Ollama } from 'ollama';

vi.mock('ollama', () => ({
    Ollama: vi.fn(),
}));

describe('OllamaService', () => {
    let mockClient: { chat: ReturnType<typeof vi.fn>; list: ReturnType<typeof vi.fn> };

    beforeEach(() => {
        mockClient = {
            chat: vi.fn(),
            list: vi.fn().mockResolvedValue({ models: [{ name: 'qwen' }] }),
        };
        vi.mocked(Ollama).mockImplementation(function MockOllama() {
            return mockClient as any;
        } as any);
    });

    it('streams chat responses chunk by chunk', async () => {
        mockClient.chat.mockResolvedValue((async function* () {
            yield { message: { thinking: 'Analyzing' } };
            yield { message: { content: 'Hello' } };
            yield { message: { content: ' World' } };
            yield { model: 'model', eval_count: 21, prompt_eval_count: 7, total_duration: 25_000_000, done: true };
        })());

        const service = new OllamaService('http://example');
        const chunks: Array<{ content?: string; thinking?: string; metadata?: Record<string, unknown> }> = [];
        for await (const chunk of service.chatStream('model', [{ role: 'user', content: 'hi' }], true)) {
            chunks.push(chunk);
        }

        expect(chunks).toEqual([
            { thinking: 'Analyzing' },
            { content: 'Hello' },
            { content: ' World' },
            { metadata: { model: 'model', eval_count: 21, prompt_eval_count: 7, total_duration: 25_000_000, done: true } },
        ]);
        expect(mockClient.chat).toHaveBeenCalledWith({
            model: 'model',
            messages: [{ role: 'user', content: 'hi' }],
            stream: true,
            think: true,
        });
    });

    it('lists available models', async () => {
        const service = new OllamaService();
        await expect(service.listModels()).resolves.toEqual({ models: [{ name: 'qwen' }] });
        expect(mockClient.list).toHaveBeenCalled();
    });
});