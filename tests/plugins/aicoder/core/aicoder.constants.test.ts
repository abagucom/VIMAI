import { describe, expect, it } from 'vitest';
import {
    AICODER_COLLAPSED_INDICATOR,
    AICODER_EXPANDED_INDICATOR,
    labeledToggleText,
    labeledValueText,
    labeledValueToggleText,
    metadataToggleText,
    metadataViewText,
    modelHeaderText,
    providerHeaderText,
    queuedPromptHeaderText,
    showModeText,
    toggleIndicator,
    viewHeaderText,
    yellowToggleIndicator,
} from '../../../../plugins/aicoder/core/aicoder.constants.js';

describe('aicoder.constants helpers', () => {
    it('builds indicator helpers for open and closed states', () => {
        expect(toggleIndicator(true)).toBe(AICODER_EXPANDED_INDICATOR);
        expect(toggleIndicator(false)).toBe(AICODER_COLLAPSED_INDICATOR);
        expect(yellowToggleIndicator(true)).toContain(AICODER_EXPANDED_INDICATOR);
        expect(labeledToggleText('Metadata', false)).toContain('Metadata:');
    });

    it('formats labeled value helper text', () => {
        expect(labeledValueText('Model', 'qwen')).toBe('Model: qwen');
        expect(labeledValueToggleText('Provider', 'Ollama', true)).toContain('Provider: Ollama');
        expect(providerHeaderText('Ollama', false)).toContain('Provider: Ollama');
        expect(modelHeaderText('qwen3', true)).toContain('Model: qwen3');
    });

    it('formats metadata and view helper text', () => {
        expect(showModeText(true)).toBe('Parsed');
        expect(showModeText(false)).toBe('Raw');
        expect(viewHeaderText(true)).toBe('Parsed');
        expect(metadataToggleText(true)).toContain('Metadata:');
        expect(metadataViewText(false)).toContain('View:');
    });

    it('formats queued prompt headers for active and queued states', () => {
        expect(queuedPromptHeaderText(1, 0)).toBe('Queued 1');
        expect(queuedPromptHeaderText(2, 1)).toBe('Queued 2 • 1 attachment');
        expect(queuedPromptHeaderText(3, 2, 'active')).toBe('Sent 3 • 2 attachments');
    });
});