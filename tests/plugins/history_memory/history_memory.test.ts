import fs from 'fs-extra';
import path from 'path';
import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import {
    clearHistoryStoreForTest,
    estimateTokens,
    getHistorySnapshot,
    HistoryMemoryPlugin,
    recomputeHistorySummary,
} from '../../../plugins/history_memory/history_memory.plugin';
import { vi } from 'vitest';
import { OllamaService } from '../../../src/core/ollama.service.js';

vi.mock('../../../src/core/ollama.service.js', () => {
    return {
        OllamaService: class OllamaService {
            async *chatStream() {
                yield { content: 'Mocked LLM summary for Turn 1 and others.' };
            }
        }
    };
});

describe('HistoryMemoryPlugin', () => {
    let plugin: HistoryMemoryPlugin;
    const logPath = path.join(process.cwd(), 'temp', 'history_memory.log');

    beforeEach(() => {
        clearHistoryStoreForTest();
        plugin = new HistoryMemoryPlugin();
    });

    afterEach(async () => {
        await fs.remove(logPath);
    });

    it('updateHistory appends items', () => {
        plugin.updateHistory('req1', 'res1');
        plugin.updateHistory('req2', 'res2');
        expect(getHistorySnapshot().items.length).toBe(2);
        expect(getHistorySnapshot().items[0].request).toBe('req1');
    });

    it('updateSummary sets summary', () => {
        plugin.updateSummary('cool summary');
        expect(getHistorySnapshot().summary).toBe('cool summary');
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

    it('estimates tokens with the Rust-era approximation', () => {
        expect(estimateTokens('')).toBe(0);
        expect(estimateTokens('abcd')).toBe(1);
        expect(estimateTokens('abcde')).toBe(2);
    });

    it('recomputes the summary when history crosses the configured threshold', async () => {
        plugin.updateHistory('hello'.repeat(80), 'world'.repeat(80));
        await recomputeHistorySummary(256, 0.5, 0.1, 0.2, 'http://localhost:11434', 'model');

        expect(getHistorySnapshot().summary).toContain('Mocked LLM summary');
    });

    it('logs readable memory updates', async () => {
        plugin.updateHistory('req', 'res');
        plugin.updateSummary('summary');

        const content = await fs.readFile(logPath, 'utf-8');
        expect(content).toContain('saved turn 1 to memory');
        expect(content).toContain('updated conversation summary');
    });
});
