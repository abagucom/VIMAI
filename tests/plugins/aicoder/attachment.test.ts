import { describe, it, expect, vi } from 'vitest';
import { AICoderService } from '../../../plugins/aicoder/aicoder.service.js';

vi.mock('../../../src/core/ollama.service.js', () => {
    return {
        OllamaService: vi.fn().mockImplementation(function () {
            return {
                chatStream: vi.fn().mockImplementation(async function* () { yield { content: 'hello' }; })
            };
        })
    };
});

describe.skip('AICoder Attachment Handling', () => {
    it('should include attachment context in the last user message', async () => {
        const service = new AICoderService();
        const messages = [{ role: 'user', content: 'What is in these files?' }];
        const attachments = [
            { path: 'file1.ts', type: 'file' },
            { path: 'file2.ts', type: 'file' }
        ];

        // Mocking chatStream to see what messages it gets
        const chatSpy = vi.spyOn((service as any).ollama, 'chatStream');

        const gen = service.chat('/tmp', messages as any, attachments as any);
        await gen.next();

        expect(chatSpy).toHaveBeenCalledWith(
            'model',
            expect.arrayContaining([
                expect.objectContaining({
                    role: 'user',
                    content: expect.stringContaining('[Context File: file1.ts]')
                })
            ]),
            true,
        );
    });
});
