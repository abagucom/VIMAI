import { describe, it, expect, beforeEach, vi } from 'vitest';
import { AICoderPlugin } from '../../../src/plugins/aicoder/aicoder.plugin';
import { AICoderService } from '../../../src/plugins/aicoder/aicoder.service';

vi.mock('../../../src/plugins/aicoder/aicoder.service', () => {
    const mockService = {
        chat: vi.fn()
    };
    return {
        AICoderService: vi.fn().mockImplementation(function() {
            return mockService;
        })
    };
});

describe('AICoderPlugin Full Maturity', () => {
    let plugin: AICoderPlugin;
    let mockService: any;

    beforeEach(() => {
        vi.clearAllMocks();
        // Get the mock instance
        mockService = (new AICoderService() as any);
        mockService.chat.mockImplementation(async function* () {
            yield 'Hello';
            yield ' World';
        });
        plugin = new AICoderPlugin();
    });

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
            yield 'TOOL_CALL: run_command({"command": "ls"})';
            yield ' - Done';
        });
        
        (plugin as any).draft = 'run something';
        await plugin.sendMessage();
        
        // Final message should contain everything yielded
        expect((plugin as any).messages.length).toBe(2);
        expect((plugin as any).messages[1].content).toContain('Done');
    });
});
