import { describe, it, expect, beforeEach, vi } from 'vitest';
import { AICoderPlugin } from '../../../src/plugins/aicoder/aicoder.plugin';
import { AICoderService } from '../../../src/plugins/aicoder/aicoder.service';

vi.mock('../../../src/plugins/aicoder/aicoder.service');

describe('AICoder Request Flow', () => {
    let plugin: AICoderPlugin;
    let mockService: any;

    beforeEach(() => {
        vi.clearAllMocks();
        mockService = {
            chat: vi.fn().mockImplementation(async function* () {
                yield 'Part 1';
                yield ' Part 2';
            })
        };
        // @ts-ignore
        AICoderService.mockImplementation(() => mockService);
        plugin = new AICoderPlugin();
    });

    it('manages streaming response state correctly', async () => {
        (plugin as any).draft = 'hello';
        
        const promise = plugin.sendMessage();
        
        // During streaming, draft should be cleared and streamingText should be updated
        // However, sendMessage is async and we need to await it. 
        // In a real TUI, this would involve multiple ticks.
        
        await promise;
        
        expect((plugin as any).messages.length).toBe(2);
        expect((plugin as any).messages[1].content).toBe('Part 1 Part 2');
        expect((plugin as any).streamingText).toBe('');
    });

    it('handles errors in the stream gracefully', async () => {
        mockService.chat.mockImplementation(async function* () {
            throw new Error('Network failure');
        });
        
        (plugin as any).draft = 'hello';
        await plugin.sendMessage();
        
        expect((plugin as any).messages.length).toBe(2);
        expect((plugin as any).messages[1].content).toContain('Error: Error: Network failure');
    });
});
