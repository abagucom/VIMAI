import { describe, it, expect, beforeEach, vi } from 'vitest';
import { AICoderPlugin } from '../../../src/plugins/aicoder/aicoder.plugin';
import { OllamaService } from '../../../src/core/ollama.service';

vi.mock('../../../src/core/ollama.service');

describe('AICoderPlugin', () => {
    let plugin: AICoderPlugin;
    let mockOllama: any;

    beforeEach(() => {
        vi.clearAllMocks();
        mockOllama = {
            chatStream: vi.fn().mockImplementation(async function* () {
                yield 'Hello';
                yield ' World';
            })
        };
        vi.mocked(OllamaService).mockImplementation(() => mockOllama);
        plugin = new AICoderPlugin();
    });

    it('drafting text updates internal state', () => {
        plugin.handleKey('h', {}, {} as any);
        plugin.handleKey('i', {}, {} as any);
        expect((plugin as any).draft).toBe('hi');
        
        plugin.handleKey('', { name: 'backspace' }, {} as any);
        expect((plugin as any).draft).toBe('h');
    });

    it('Ctrl+a adds mock attachment', () => {
        expect((plugin as any).attachments.length).toBe(0);
        plugin.handleKey('', { full: 'C-a' }, {} as any);
        expect((plugin as any).attachments.length).toBe(1);
        expect((plugin as any).attachments[0].path).toBe('mock_file.ts');
    });

    it('sending message clears draft and attachments', async () => {
        (plugin as any).draft = 'test message';
        (plugin as any).attachments = [{ path: 'temp.ts', type: 'file' }];
        
        await plugin.sendMessage();
        
        expect((plugin as any).draft).toBe('');
        expect((plugin as any).attachments.length).toBe(0);
        expect((plugin as any).messages.length).toBe(2); // user and assistant
        expect((plugin as any).messages[1].content).toBe('Hello World');
    });

    it('persistState and restoreState round trip', () => {
        const state = {
            draft: 'saved draft',
            messages: [{ role: 'user', content: 'hello' }],
            attachments: [{ path: 'file.txt', type: 'file' }]
        };
        
        plugin.restoreState('', state);
        const persisted = plugin.persistState();
        
        expect(persisted.draft).toBe('saved draft');
        expect(persisted.messages.length).toBe(1);
        expect(persisted.attachments.length).toBe(1);
    });
});
