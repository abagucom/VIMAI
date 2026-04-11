import fs from 'fs-extra';
import path from 'path';
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { AICoderPlugin } from '../../../src/plugins/aicoder/aicoder.plugin';
import { AICoderService } from '../../../src/plugins/aicoder/aicoder.service';
import {
    clearHistoryStoreForTest,
    getHistorySnapshot,
} from '../../../src/plugins/history_memory/history_memory.plugin';

vi.mock('../../../src/plugins/aicoder/aicoder.service', () => {
    const mockService = {
        chat: vi.fn(),
        listModels: vi.fn().mockResolvedValue(['qwen3.5:9b', 'deepseek-r1']),
        setEndpoint: vi.fn(),
    };
    return {
        AICoderService: vi.fn().mockImplementation(function () {
            return mockService;
        })
    };
});

describe('AICoderPlugin Full Maturity', () => {
    let plugin: AICoderPlugin;
    let mockService: any;
    let renderSpy: ReturnType<typeof vi.fn>;
    const logPath = path.join(process.cwd(), 'temp', 'aicoder.log');

    beforeEach(async () => {
        vi.clearAllMocks();
        clearHistoryStoreForTest();
        await fs.remove(logPath);
        renderSpy = vi.fn();
        // Get the mock instance
        mockService = (new AICoderService() as any);
        mockService.chat.mockImplementation(async function* () {
            yield { content: 'Hello' };
            yield { content: ' World' };
        });
        plugin = new AICoderPlugin(renderSpy);
    });

    afterEach(async () => {
        await fs.remove(logPath);
    });

    const aicoderConfig = {
        aicoder: {
            endpoint: 'http://127.0.0.1:11434/api/generate',
            model: 'qwen3.5:9b',
            use_thinking_model: true,
            token_count: '32768',
            no_of_parallel_requests: 1,
            attach_shortcut: ['@'],
            refresh_shortcut: ['ctrl+r'],
            summary_trigger_percent: 0.8,
            output_buffer_percent: 0.5,
            summary_percent: 0.2,
            default_show_mode: 'parsed',
        },
        shortcuts: {
            nav_up: ['k', 'up'],
            nav_down: ['j', 'down'],
            nav_left: ['h', 'left'],
            nav_right: ['l', 'right'],
        },
    } as any;

    it('works', () => {
        expect(plugin.id).toBe('aicoder');
    });

    it('manages draft and navigation', () => {
        plugin.handleKey('a', { name: '' }, {} as any);
        plugin.handleKey('b', { name: '' }, {} as any);
        expect((plugin as any).draft).toBe('ab');

        plugin.handleKey('', { name: 'backspace' }, {} as any);
        expect((plugin as any).draft).toBe('a');
    });

    it('handles Esc to clear draft', () => {
        (plugin as any).draft = 'some text';
        plugin.handleKey('', { name: 'escape' }, {} as any);
        expect((plugin as any).draft).toBe('');
    });

    it('sends messages and handles streaming response', async () => {
        (plugin as any).draft = 'test message';
        await plugin.sendMessage();

        expect((plugin as any).messages.length).toBe(2);
        expect((plugin as any).messages[1].content).toBe('Hello World');
        expect((plugin as any).draft).toBe('');
        expect(getHistorySnapshot().items[0]).toEqual({ request: 'test message', response: 'Hello World' });
    });

    it('writes readable request and attachment logs', async () => {
        plugin.restoreState('/home/aman/Desktop/VIMAI', {});
        plugin.onOpenFilesChanged?.(['/tmp/example.ts']);
        await plugin.handleKey('@', { name: '@', full: '@', sequence: '@', ctrl: false, meta: false, shift: false }, {
            aicoder: {
                endpoint: 'http://127.0.0.1:11434/api/generate',
                model: 'qwen3.5:9b',
                use_thinking_model: true,
                token_count: '32768',
                no_of_parallel_requests: 1,
                attach_shortcut: ['@'],
                refresh_shortcut: ['ctrl+r'],
                summary_trigger_percent: 0.8,
                output_buffer_percent: 0.5,
                summary_percent: 0.2,
                default_show_mode: 'parsed',
            },
        } as any);

        (plugin as any).draft = 'Explain the change';
        await plugin.sendMessage();

        const content = await fs.readFile(logPath, 'utf-8');
        expect(content).toContain('attached /tmp/example.ts');
        expect(content).toContain('sent prompt with 1 attachments using qwen3.5:9b (thinking on): Explain the change');
        expect(content).toContain('assistant> Hello World');
        expect(content).toContain('received response from');
    });

    it('persists and restores state correctly', () => {
        const state = {
            draft: 'saved',
            messages: [{ role: 'user', content: 'hi' }],
            attachments: [{ path: 'f.ts', type: 'file' }]
        };
        plugin.restoreState('/cwd', state);
        expect((plugin as any).cwd).toBe('/cwd');
        expect((plugin as any).draft).toBe('saved');

        const persisted = plugin.persistState();
        expect(persisted.draft).toBe('saved');
    });

    it('handles streaming errors gracefully', async () => {
        mockService.chat.mockImplementation(async function* () {
            throw new Error('Explosion');
        });
        (plugin as any).draft = 'test';
        await plugin.sendMessage();
        expect((plugin as any).messages[1].content).toContain('Error: Error: Explosion');
    });

    it('simulates tool call and loop-back', async () => {
        mockService.chat.mockImplementation(async function* () {
            yield { content: 'TOOL_CALL: run_command({"command": "ls"})' };
            yield { content: ' - Done' };
        });

        (plugin as any).draft = 'run something';
        await plugin.sendMessage();

        // Final message should contain everything yielded
        expect((plugin as any).messages.length).toBe(2);
        expect((plugin as any).messages[1].content).toContain('Done');
    });

    it('handles vertical navigation correctly', () => {
        (plugin as any).messages = [{ role: 'user', content: 'test' }];
        plugin.handleKey('', { name: 'down' }, {} as any);
        const afterDown = (plugin as any).nav.getCursorRow();
        expect(afterDown).toBeGreaterThan(0);
        plugin.handleKey('', { name: 'up' }, {} as any);
        expect((plugin as any).nav.getCursorRow()).toBe(afterDown - 1);
    });

    it('adds a real workspace attachment instead of a mock path', async () => {
        plugin.restoreState('/home/aman/Desktop/VIMAI', {});
        await plugin.handleKey('@', { name: '@', full: '@', sequence: '@', ctrl: false, meta: false, shift: false }, {
            aicoder: {
                endpoint: 'http://127.0.0.1:11434/api/generate',
                model: 'qwen3.5:9b',
                use_thinking_model: true,
                token_count: '32768',
                no_of_parallel_requests: 1,
                attach_shortcut: ['@'],
                refresh_shortcut: ['ctrl+r'],
                summary_trigger_percent: 0.8,
                output_buffer_percent: 0.5,
                summary_percent: 0.2,
                default_show_mode: 'raw',
            },
        } as any);

        expect((plugin as any).attachments).toHaveLength(1);
        expect((plugin as any).attachments[0].path).toContain('vimai.toml');
        expect((plugin as any).attachments[0].type).toBe('context');
        expect((plugin as any).markdownParsed).toBe(false);
        expect((plugin as any).options.num_ctx).toBe(32768);
    });

    it('prefers the most recent open file as an attachment', async () => {
        plugin.restoreState('/home/aman/Desktop/VIMAI', {});
        plugin.onOpenFilesChanged?.(['/tmp/a.ts', '/tmp/b.ts']);
        await plugin.handleKey('@', { name: '@', full: '@', sequence: '@', ctrl: false, meta: false, shift: false }, {
            aicoder: {
                endpoint: 'http://127.0.0.1:11434/api/generate',
                model: 'qwen3.5:9b',
                use_thinking_model: true,
                token_count: '32768',
                no_of_parallel_requests: 1,
                attach_shortcut: ['@'],
                refresh_shortcut: ['ctrl+r'],
                summary_trigger_percent: 0.8,
                output_buffer_percent: 0.5,
                summary_percent: 0.2,
                default_show_mode: 'parsed',
            },
        } as any);

        expect((plugin as any).attachments[0]).toEqual({ path: '/tmp/b.ts', type: 'file' });
    });

    it('refreshes models from the configured endpoint when the refresh shortcut is used', async () => {
        (plugin as any).modelOpen = true;

        const commands = await plugin.handleKey('', { name: 'r', full: 'C-r', sequence: '\u0012', ctrl: true, meta: false, shift: false }, {
            aicoder: {
                endpoint: 'http://127.0.0.1:11434/api/generate',
                model: 'qwen3.5:9b',
                use_thinking_model: true,
                token_count: '32768',
                no_of_parallel_requests: 1,
                attach_shortcut: ['@'],
                refresh_shortcut: ['ctrl+r'],
                summary_trigger_percent: 0.8,
                output_buffer_percent: 0.5,
                summary_percent: 0.2,
                default_show_mode: 'parsed',
            },
        } as any);

        expect(mockService.listModels).toHaveBeenCalledWith('http://127.0.0.1:11434/api/generate');
        expect(commands).toEqual([{ type: 'SetStatus', payload: 'Refreshed available models' }]);
    });

    it('streams thinking output immediately and forwards the thinking-mode config', async () => {
        let releaseStream: (() => void) | null = null;
        mockService.chat.mockImplementation(async function* (_cwd: string, _messages: unknown[], _attachments: unknown[], runtimeConfig: any) {
            expect(runtimeConfig).toMatchObject({
                endpoint: 'http://127.0.0.1:11434/api/generate',
                model: 'qwen3.5:9b',
                useThinkingModel: false,
            });

            yield { thinking: 'Reasoning in public' };
            await new Promise<void>(resolve => {
                releaseStream = resolve;
            });
            yield { content: 'Final answer' };
        });

        await plugin.handleKey('', { name: '' }, {
            aicoder: {
                endpoint: 'http://127.0.0.1:11434/api/generate',
                model: 'qwen3.5:9b',
                use_thinking_model: false,
                token_count: '32768',
                no_of_parallel_requests: 1,
                attach_shortcut: ['@'],
                refresh_shortcut: ['ctrl+r'],
                summary_trigger_percent: 0.8,
                output_buffer_percent: 0.5,
                summary_percent: 0.2,
                default_show_mode: 'parsed',
            },
        } as any);

        (plugin as any).draft = 'Explain this';
        const pending = plugin.sendMessage();
        await new Promise(resolve => setImmediate(resolve));

        expect(renderSpy).toHaveBeenCalled();
        expect(plugin.renderLines(80).some(line => line.includes('THINKING:'))).toBe(true);
        expect(plugin.renderLines(80).some(line => line.includes('Reasoning in public'))).toBe(true);

        const streamingLogContent = await fs.readFile(logPath, 'utf-8');
        expect(streamingLogContent).toContain('thinking> Reasoning in public');

        releaseStream?.();
        await pending;

        const finalLogContent = await fs.readFile(logPath, 'utf-8');
        expect(finalLogContent).toContain('assistant> Final answer');
        expect((plugin as any).messages.at(-1)).toMatchObject({
            content: 'Final answer',
            thinking: 'Reasoning in public',
        });
        expect(plugin.renderLines(80).some(line => line.includes('Reasoning in public'))).toBe(true);
        expect((plugin as any).streamingThinkingText).toBe('');
        expect((plugin as any).streamingText).toBe('');
    });

    it('opens and navigates options with keyboard controls', async () => {
        await plugin.handleKey('', { name: 'space', sequence: ' ' }, aicoderConfig);
        expect((plugin as any).optionsOpen).toBe(true);
        expect((plugin as any).selectedOptionIdx).toBe(0);

        await plugin.handleKey('', { name: 'j', sequence: 'j' }, aicoderConfig);
        expect((plugin as any).selectedOptionIdx).toBe(1);

        const previousTopP = (plugin as any).options.top_p;
        await plugin.handleKey('', { name: 'right', sequence: '\u001b[C' }, aicoderConfig);
        expect((plugin as any).options.top_p).not.toBe(previousTopP);

        await plugin.handleKey('', { name: 'escape', sequence: '\u001b' }, aicoderConfig);
        expect((plugin as any).optionsOpen).toBe(false);
    });

    it('toggles menus via handleClick', () => {
        // Mock click on "Model" part of header (approx col 40)
        plugin.handleClick({} as any, 40, 0);
        expect((plugin as any).modelOpen).toBe(true);
        expect((plugin as any).providerOpen).toBe(false);

        // Mock click on "Provider" part (approx col 15)
        plugin.handleClick({} as any, 15, 0);
        expect((plugin as any).providerOpen).toBe(true);
        expect((plugin as any).modelOpen).toBe(false);
    });

    it('adjusts parameters via handleClick in Options menu', () => {
        (plugin as any).optionsOpen = true;
        const initialTemp = (plugin as any).options.temperature;

        // Mock click on temperature line (row 2 if modelOpen is false)
        plugin.handleClick({} as any, 5, 2);
        expect((plugin as any).options.temperature).toBeCloseTo(initialTemp + 0.1);
    });

    it('switches models via handleClick in Model menu', () => {
        (plugin as any).modelOpen = true;
        // Mock click on second model (row 3)
        plugin.handleClick({} as any, 5, 3);
        expect((plugin as any).selectedModelIdx).toBe(1);
        expect((plugin as any).modelOpen).toBe(false);
    });
});
