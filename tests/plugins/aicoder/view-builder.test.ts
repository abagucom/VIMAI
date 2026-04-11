import { describe, expect, it } from 'vitest';
import { AICoderViewBuilder } from '../../../src/plugins/aicoder/view-builder';

describe('AICoderViewBuilder', () => {
    it('does not render the bottom hint help line', () => {
        const lines = AICoderViewBuilder.renderLines(
            [{ role: 'user', content: 'hi' }],
            [],
            'hello',
            '',
            60,
            0,
            5,
            {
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
                providerOpen: false,
                availableModels: ['qwen3.5:9b'],
                markdownParsed: false,
            },
        );

        expect(lines.some(line => line.includes('Enter: send'))).toBe(false);
        expect(lines.some(line => line.includes('refresh models'))).toBe(false);
        expect(lines[lines.length - 1]).toContain('Prompt:');
    });
});