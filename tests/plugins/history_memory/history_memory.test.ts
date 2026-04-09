import { describe, it, expect, beforeEach } from 'vitest';
import { HistoryMemoryPlugin } from '../../../src/plugins/history_memory/history_memory.plugin';

describe('HistoryMemoryPlugin', () => {
    let plugin: HistoryMemoryPlugin;

    beforeEach(() => {
        plugin = new HistoryMemoryPlugin();
    });

    it('updateHistory appends items', () => {
        plugin.updateHistory('req1', 'res1');
        plugin.updateHistory('req2', 'res2');
        expect((plugin as any).items.length).toBe(2);
        expect((plugin as any).items[0].request).toBe('req1');
    });

    it('updateSummary sets summary', () => {
        plugin.updateSummary('cool summary');
        expect((plugin as any).summary).toBe('cool summary');
    });

    it('renderLines shows summary and history', () => {
        plugin.updateSummary('summary text');
        plugin.updateHistory('q', 'a');
        const lines = plugin.renderLines(80);
        const combined = lines.join('\n');
        expect(combined).toContain('summary text');
        expect(combined).toContain('q');
        expect(combined).toContain('a');
    });

    it('persistState and restoreState round trip', () => {
        const state = {
            summary: 'saved',
            items: [{ request: 'r', response: 'a' }]
        };
        plugin.restoreState('', state);
        expect(plugin.persistState()).toEqual(state);
    });
});
