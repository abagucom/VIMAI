import { describe, it, expect } from 'vitest';
import { Pane, PaneManager, PaneType } from '../../src/core/pane.js';

describe('Pane', () => {
    it('buffers data and emits events', () => {
        const pane = new Pane('pane-1', PaneType.Terminal);
        let received = '';
        pane.on('data', data => {
            received = data;
        });

        pane.addData('hello');

        expect(pane.buffer).toEqual(['hello']);
        expect(received).toBe('hello');
    });

    it('caps the buffer at 1000 entries', () => {
        const pane = new Pane('pane-2');
        for (let index = 0; index < 1001; index += 1) {
            pane.addData(`line-${index}`);
        }

        expect(pane.buffer.length).toBe(1000);
        expect(pane.buffer[0]).toBe('line-1');
    });
});

describe('PaneManager', () => {
    it('creates panes and tracks the active pane', () => {
        const manager = new PaneManager();
        const first = manager.createPane();
        const second = manager.createPane(PaneType.Editor);

        expect(manager.getActivePane()?.id).toBe(first.id);
        manager.setActivePane(second.id);
        expect(manager.getActivePane()?.id).toBe(second.id);
        expect(manager.getAllPanes()).toHaveLength(2);
    });
});