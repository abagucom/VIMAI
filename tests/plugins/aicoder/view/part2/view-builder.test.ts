import { describe, expect, it } from 'vitest';
import { AICODER_COMPOSER_MAX_VISIBLE_LINES, AICODER_ROW_MARKER_WIDTH } from '../../../../../plugins/aicoder/core/aicoder.constants.js';
import { AICoderViewBuilder } from '../../../../../plugins/aicoder/tools/view/view-builder.js';
import { TextUtils } from '../../../../../plugins/aicoder/tools/view/text-utils.js';

describe('AICoderViewBuilder', () => {
    it('does not render the bottom hint help line', () => {
        const lines = AICoderViewBuilder.renderLines(
            [{ id: '1', parentId: null, role: 'user', content: 'hi' }],
            [],
            'hello',
            '',
            '',
            60,
            0,
            5,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: true,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 4,
            },
        );

        expect(lines.some((line: string) => line.includes('Enter: send'))).toBe(false);
        expect(lines.some((line: string) => line.includes('refresh models'))).toBe(false);
        expect(lines.some((line: string) => line.includes('┌ Prompt'))).toBe(true);
        expect(lines[lines.length - 1]).toContain('┃');
    });

    it('pins the composer to the bottom of the viewport and grows it upward', () => {
        const lines = AICoderViewBuilder.renderLines(
            [{ id: '1', parentId: null, role: 'assistant', content: 'Final answer above the composer' }],
            [],
            'A prompt that should wrap across multiple lines in the composer box',
            '',
            '',
            44,
            0,
            67,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: true,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 11,
            },
            12,
        );

        expect(lines).toHaveLength(12);
        expect(lines.some((line: string) => line.includes('Final answer above the composer'))).toBe(true);
        expect(lines[lines.length - 3]).toContain('┌ Prompt');
        expect(lines[lines.length - 2]).toContain('│');
        expect(lines[lines.length - 1]).toContain('┃');
    });

    it('renders queued prompt boxes above the active composer', () => {
        const lines = AICoderViewBuilder.renderLines(
            [],
            [],
            'active prompt',
            '',
            '',
            48,
            0,
            'active prompt'.length,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: true,
                queuedPrompts: [
                    { id: '1', content: 'sent first prompt', attachments: [], status: 'active' },
                    { id: '2', content: 'queued second prompt', attachments: [{ path: '/tmp/example.ts', type: 'file' }] },
                ],
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 8,
            },
            14,
        );

        const queuedFirstRow = lines.findIndex((line: string) => line.includes('Sent 1'));
        const queuedSecondRow = lines.findIndex((line: string) => line.includes('Queued 1'));
        const activePromptRow = lines.findIndex((line: string) => line.includes('┌ Prompt'));

        expect(queuedFirstRow).toBeGreaterThan(-1);
        expect(queuedSecondRow).toBeGreaterThan(queuedFirstRow);
        expect(activePromptRow).toBeGreaterThan(queuedSecondRow);
        expect(lines.some((line: string) => line.includes('sent first prompt'))).toBe(true);
        expect(lines.some((line: string) => line.includes('1 attachment'))).toBe(true);
        expect(lines.some((line: string) => line.includes('active prompt'))).toBe(true);
    });

    it('caps the composer height and keeps the cursor on the visible tail of long prompts', () => {
        const draft = 'line one line two line three line four line five line six line seven line eight line nine line ten line eleven line twelve line thirteen line fourteen line fifteen line sixteen line seventeen line eighteen line nineteen line twenty';
        const innerWidth = 30;
        const composerWidth = innerWidth - AICODER_ROW_MARKER_WIDTH - 4;
        const totalWrappedLines = TextUtils.wrapTextWithOffsets(draft, composerWidth).length;
        const expectedVisibleLines = Math.min(totalWrappedLines, AICODER_COMPOSER_MAX_VISIBLE_LINES);
        const expectedStartLine = totalWrappedLines > AICODER_COMPOSER_MAX_VISIBLE_LINES
            ? totalWrappedLines - AICODER_COMPOSER_MAX_VISIBLE_LINES + 1
            : 1;
        const lines = AICoderViewBuilder.renderLines(
            [],
            [],
            draft,
            '',
            '',
            innerWidth,
            0,
            draft.length,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: true,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 13,
            },
            14,
        );

        expect(lines.some((line: string) => line.includes(`${expectedStartLine}-${totalWrappedLines}/${totalWrappedLines}`))).toBe(true);
        expect(lines.filter((line: string) => line.includes('{gray-fg}│{/gray-fg}')).length).toBe(expectedVisibleLines);
        expect(lines[lines.length - 1]).toContain('┃');
    });

    it('renders a visible selection inside the composer', () => {
        const lines = AICoderViewBuilder.renderLines(
            [],
            [],
            'hello world',
            '',
            '',
            40,
            0,
            11,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: true,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 6,
                promptSelectionStart: 0,
                promptSelectionEnd: 5,
            },
            10,
        );

        expect(lines.some((line: string) => line.includes('{white-bg}hello{/white-bg}'))).toBe(true);
        expect(lines.some((line: string) => line.includes('┃'))).toBe(false);
    });

    it('renders transcript row selections with visible highlighting', () => {
        const lines = AICoderViewBuilder.renderLines(
            [{ id: '1', parentId: null, role: 'assistant', content: 'Selected transcript line' }],
            [],
            '',
            '',
            '',
            60,
            0,
            0,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: true,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 1,
                transcriptSelectionStartRow: 0,
                transcriptSelectionEndRow: 0,
            },
            8,
        );

        expect(lines.some((line: string) => line.includes('{white-bg}ASSISTANT: Selected transcript line{/white-bg}'))).toBe(true);
    });

    it('renders thinking chunks while a streamed response is in progress', () => {
        const lines = AICoderViewBuilder.renderLines(
            [],
            [],
            '',
            '',
            'Working through the answer',
            60,
            0,
            0,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: false,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 3,
            },
        );

        expect(lines.some((line: string) => line.includes('THINKING:'))).toBe(true);
        expect(lines.some((line: string) => line.includes('Working through the answer'))).toBe(true);
        expect(lines.some((line: string) => line.includes('ASSISTANT:'))).toBe(false);
    });

    it('shows a request-sent progress line before the first response chunk arrives', () => {
        const lines = AICoderViewBuilder.renderLines(
            [{
                id: '1',
                parentId: null,
                role: 'assistant',
                content: '',
                pending: true,
                awaitingResponse: true,
                pendingStatusFrame: 1,
                requestStartedAt: Date.now() - 500,
            }],
            [],
            '',
            '',
            '',
            60,
            0,
            0,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: false,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 3,
            },
        );

        expect(lines.some((line: string) => line.includes('Request sent to Ollama'))).toBe(true);
        expect(lines.some((line: string) => line.includes('ASSISTANT:'))).toBe(false);
    });

    it('renders persisted assistant reasoning after the final answer is stored', () => {
        const lines = AICoderViewBuilder.renderLines(
            [{ id: '1', parentId: null, role: 'assistant', content: 'Final answer', thinking: 'Reasoning stays visible' }],
            [],
            '',
            '',
            '',
            60,
            0,
            0,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: false,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 3,
            },
        );

        expect(lines.some((line: string) => line.includes('Reasoning stays visible'))).toBe(true);
        expect(lines.some((line: string) => line.includes('Final answer'))).toBe(true);
    });

    it('shows provider and model toggles in the header and renders metadata tables inline', () => {
        const lines = AICoderViewBuilder.renderLines(
            [{
                id: '1',
                parentId: null,
                role: 'assistant',
                content: 'Final answer',
                metadata: {
                    model: 'qwen3.5:9b',
                    prompt_eval_count: 32,
                    eval_count: 96,
                    total_duration: 250_000_000,
                    done: true,
                },
                metadataOpen: true,
            }],
            [],
            '',
            '',
            '',
            70,
            0,
            0,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: true,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 4,
            },
        );

        expect(lines[0]).toContain('Provider: Ollama {yellow-fg}[+]{/yellow-fg}');
        expect(lines[0]).toContain('Model: qwen3.5:9b {yellow-fg}[+]{/yellow-fg}');
        expect(lines.some((line: string) => line.includes('Metadata: {yellow-fg}[-]{/yellow-fg}'))).toBe(true);
        expect(lines.some((line: string) => line.includes('View: {yellow-fg}Parsed{/yellow-fg}'))).toBe(true);
        expect(lines.some((line: string) => line.includes('prompt tokens'))).toBe(true);
        expect(lines.some((line: string) => line.includes('response tokens'))).toBe(true);
        expect(lines.some((line: string) => line.includes('250.00 ms'))).toBe(true);
    });

    it('keeps the selected model visible in a narrow sidebar header', () => {
        const lines = AICoderViewBuilder.renderLines(
            [],
            [],
            '',
            '',
            '',
            48,
            0,
            0,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: false,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 0,
            },
        );

        expect(lines[0]).toContain('Provider: Ollama {yellow-fg}[+]{/yellow-fg}');
        expect(lines[0]).toContain('>Model: qwen3.5:9b {yellow-fg}[+]{/yellow-fg}');
        expect(lines[0]).not.toContain('{yellow-bg}');
    });

    it('renders raw metadata when parsed mode is disabled', () => {
        const lines = AICoderViewBuilder.renderLines(
            [{
                id: '1',
                parentId: null,
                role: 'assistant',
                content: 'Final answer',
                metadata: {
                    model: 'qwen3.5:9b',
                    eval_count: 96,
                    done: true,
                },
                metadataOpen: true,
            }],
            [],
            '',
            '',
            '',
            70,
            0,
            0,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: false,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 4,
            },
        );

        expect(lines.some((line: string) => line.includes('Metadata: {yellow-fg}[-]{/yellow-fg}'))).toBe(true);
        expect(lines.some((line: string) => line.includes('View: {yellow-fg}Raw{/yellow-fg}'))).toBe(true);
        expect(lines.some((line: string) => line.includes('"model": "qwen3.5:9b"'))).toBe(true);
        expect(lines.some((line: string) => line.includes('prompt tokens'))).toBe(false);
    });

    it('renders the reset row when the options panel is open', () => {
        const lines = AICoderViewBuilder.renderLines(
            [],
            [],
            '',
            '',
            '',
            60,
            0,
            0,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: true,
                selectedOptionIdx: 5,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: false,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 1,
            },
        );

        expect(lines.some((line: string) => line.includes('reset values'))).toBe(true);
    });

    it('renders a visible gutter marker for the selected row', () => {
        const lines = AICoderViewBuilder.renderLines(
            [{ id: '1', parentId: null, role: 'assistant', content: 'Final answer' }],
            [],
            '',
            '',
            '',
            60,
            0,
            0,
            {
                provider: 'Ollama',
                availableProviders: ['Ollama'],
                model: 'qwen3.5:9b',
                options: {
                    temperature: 0.7,
                    top_p: 0.9,
                    top_k: 40,
                    num_ctx: 2048,
                    repeat_penalty: 1.1,
                },
                modelOpen: false,
                optionsOpen: false,
                selectedOptionIdx: 0,
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                metadataParsed: false,
                selectedHeaderSection: 'model',
                treeOpen: false,
                selectedRow: 3,
            },
        );

        expect(lines[3]).toContain('{yellow-fg}> {/yellow-fg}');
        expect(lines[0].startsWith('  ')).toBe(true);
    });
});