import { beforeEach, describe, expect, it, vi } from 'vitest';

const {
    executeMock,
    instructionLoadMock,
    instructionServiceMock,
    listModelsMock,
    ollamaInstances,
    ollamaServiceMock,
} = vi.hoisted(() => {
    const executeMock = vi.fn();
    const instructionLoadMock = vi.fn();
    const instructionServiceMock = vi.fn().mockImplementation(function (this: Record<string, unknown>) {
        Object.assign(this, {
            loadInstructions: instructionLoadMock,
        });
    });
    const listModelsMock = vi.fn();
    const ollamaInstances: Array<{ chatStream: ReturnType<typeof vi.fn>; listModels: ReturnType<typeof vi.fn>; host: string }> = [];
    const ollamaServiceMock = vi.fn().mockImplementation(function (this: Record<string, unknown>, host: string) {
        const instance = {
            chatStream: vi.fn(),
            listModels: listModelsMock,
            host,
        };
        Object.assign(this, instance);
        ollamaInstances.push(this as typeof instance);
    });

    return {
        executeMock,
        instructionLoadMock,
        instructionServiceMock,
        listModelsMock,
        ollamaInstances,
        ollamaServiceMock,
    };
});

vi.mock('../../../src/core/ollama.service.js', () => ({
    OllamaService: ollamaServiceMock,
}));

vi.mock('../../../plugins/aicoder/instruction.service.js', () => ({
    InstructionService: instructionServiceMock,
}));

vi.mock('../../../plugins/aicoder/aicoder.tools.js', () => ({
    ToolExecutor: {
        execute: executeMock,
    },
}));

import { AICoderService } from '../../../plugins/aicoder/aicoder.service.js';

async function* streamChunks(chunks: Array<{ content?: string; metadata?: Record<string, unknown> }>) {
    for (const chunk of chunks) {
        yield chunk;
    }
}

describe('AICoderService', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        ollamaInstances.length = 0;
        instructionLoadMock.mockResolvedValue('');
    });

    it('resolves endpoint hosts and falls back for invalid URLs', () => {
        expect((AICoderService as any).resolveHost('http://localhost:11434/api/generate')).toBe('http://localhost:11434');
        expect((AICoderService as any).resolveHost('https://example.com/v1/chat')).toBe('https://example.com');
        expect((AICoderService as any).resolveHost('not-a-url')).toBe('http://127.0.0.1:11434');
    });

    it('recreates the Ollama client only when the endpoint host changes', () => {
        const service = new AICoderService('http://localhost:11434/api/generate');

        expect(ollamaServiceMock).toHaveBeenCalledTimes(1);

        service.setEndpoint('http://localhost:11434/api/tags');
        expect(ollamaServiceMock).toHaveBeenCalledTimes(1);

        service.setEndpoint('http://127.0.0.1:11435/api/generate');
        expect(ollamaServiceMock).toHaveBeenCalledTimes(2);
    });

    it('lists models, filtering invalid names and handling malformed responses', async () => {
        listModelsMock.mockResolvedValueOnce({
            models: [
                { name: 'qwen3.5:9b' },
                { name: 42 },
                null,
                { name: 'deepseek-r1' },
            ],
        });

        const service = new AICoderService();

        await expect(service.listModels('http://localhost:11434/api/generate')).resolves.toEqual([
            'qwen3.5:9b',
            'deepseek-r1',
        ]);

        listModelsMock.mockResolvedValueOnce({ models: null });
        await expect(service.listModels('http://localhost:11434/api/generate')).resolves.toEqual([]);

        listModelsMock.mockResolvedValueOnce(undefined);
        await expect(service.listModels('http://localhost:11434/api/generate')).resolves.toEqual([]);
    });

    it('finds the last user message index', () => {
        const service = new AICoderService();

        expect((service as any).getLastUserMessageIndex([
            { role: 'system', content: 'sys' },
            { role: 'user', content: 'first' },
            { role: 'assistant', content: 'reply' },
            { role: 'user', content: 'last' },
        ])).toBe(3);
        expect((service as any).getLastUserMessageIndex([
            { role: 'assistant', content: 'reply' },
        ])).toBe(-1);
    });

    it('adds instruction and attachment context before streaming chat responses', async () => {
        instructionLoadMock.mockResolvedValue('repo instructions');

        const service = new AICoderService('http://localhost:11434/api/generate');
        const activeInstance = ollamaInstances[0];
        activeInstance.chatStream.mockReturnValueOnce(streamChunks([{ content: 'hello' }]));

        const chunks: Array<{ content?: string; metadata?: Record<string, unknown> }> = [];
        for await (const chunk of service.chat(
            '/workspace',
            [{ role: 'user', content: 'What changed?' }] as any,
            [{ path: 'file1.ts', type: 'file' }] as any,
            { endpoint: 'http://localhost:11434/api/generate', model: 'qwen3.5:9b', useThinkingModel: false },
        )) {
            chunks.push(chunk);
        }

        expect(instructionLoadMock).toHaveBeenCalledWith('/workspace', ['file1.ts']);
        expect(activeInstance.chatStream).toHaveBeenCalledWith(
            'qwen3.5:9b',
            expect.arrayContaining([
                expect.objectContaining({ role: 'system', content: expect.stringContaining('You are a powerful AI assistant') }),
                expect.objectContaining({ role: 'system', content: 'repo instructions' }),
                expect.objectContaining({ role: 'user', content: expect.stringContaining('[Context File: file1.ts]') }),
            ]),
            false,
        );
        expect(chunks).toEqual([{ content: 'hello' }]);
    });

    it('executes tool calls, loops with the tool result, and tolerates bad tool JSON', async () => {
        executeMock.mockResolvedValue('{"stdout":"/workspace"}');

        const service = new AICoderService('http://localhost:11434/api/generate');
        const activeInstance = ollamaInstances[0];
        activeInstance.chatStream
            .mockReturnValueOnce(streamChunks([{ content: 'TOOL_CALL: run_linux({"command":"pwd"})' }]))
            .mockReturnValueOnce(streamChunks([{ content: 'done' }]));

        const chunks: Array<{ content?: string; metadata?: Record<string, unknown> }> = [];
        for await (const chunk of service.chat(
            '/workspace',
            [{ role: 'user', content: 'pwd' }] as any,
            [] as any,
            { endpoint: 'http://localhost:11434/api/generate', model: 'qwen3.5:9b', useThinkingModel: true },
        )) {
            chunks.push(chunk);
        }

        expect(executeMock).toHaveBeenCalledWith('/workspace', {
            name: 'run_linux',
            arguments: { command: 'pwd' },
        });
        expect(chunks).toEqual([
            { content: 'TOOL_CALL: run_linux({"command":"pwd"})' },
            { content: '\n[Tool Executed: run_linux]\n' },
            { content: 'done' },
        ]);

        activeInstance.chatStream.mockReset();
        executeMock.mockReset();
        executeMock.mockResolvedValue('{"error":"bad args"}');
        activeInstance.chatStream
            .mockReturnValueOnce(streamChunks([{ content: 'TOOL_CALL: run_linux({not json})' }]))
            .mockReturnValueOnce(streamChunks([{ content: 'done' }]));

        const parseFailureChunks: Array<{ content?: string; metadata?: Record<string, unknown> }> = [];
        for await (const chunk of service.chat(
            '/workspace',
            [{ role: 'user', content: 'pwd' }] as any,
            [] as any,
            { endpoint: 'http://localhost:11434/api/generate', model: 'qwen3.5:9b', useThinkingModel: true },
        )) {
            parseFailureChunks.push(chunk);
        }

        expect(executeMock).toHaveBeenCalledWith('/workspace', {
            name: 'run_linux',
            arguments: { error: 'Failed to parse arguments' },
        });
        expect(parseFailureChunks.at(-1)).toEqual({ content: 'done' });
    });
});