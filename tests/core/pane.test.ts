import { describe, it, expect } from 'vitest';
import { SplitDirection } from '../../src/core/layout.js';
import {
    Pane,
    PaneManager,
    PaneType,
    PRIMARY_PANE_ID,
    SECONDARY_PANE_ID,
} from '../../src/core/pane.js';

describe('Pane', () => {
    it('buffers data and emits events', () => {
        const pane = new Pane(1, PaneType.Terminal);
        let received = '';
        pane.on('data', data => {
            received = data;
        });

        pane.addData('hello');

        expect(pane.buffer).toEqual(['hello']);
        expect(received).toBe('hello');
    });

    it('caps the buffer at 1000 entries', () => {
        const pane = new Pane(2);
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

    it('restores default startup panes and persisted commands', () => {
        const manager = new PaneManager();
        manager.restore(
            { layout: null, focused: PRIMARY_PANE_ID, nextPaneId: 8, paneCommands: { 2: 'hx', 3: 'git status' } },
            { primary: 'nvim', secondary: 'htop' },
        );

        expect(manager.getPane(PRIMARY_PANE_ID)?.lastCommand).toBe('hx');
        expect(manager.getPane(SECONDARY_PANE_ID)?.lastCommand).toBe('git status');
        expect(manager.getActivePaneId()).toBe(PRIMARY_PANE_ID);
        expect(manager.getNextPaneId()).toBe(8);
    });

    it('self-heals invalid focused pane ids and next pane ids during restore', () => {
        const manager = new PaneManager();
        manager.restore(
            {
                layout: {
                    type: 'TabGroup',
                    active: 0,
                    panes: [PRIMARY_PANE_ID, SECONDARY_PANE_ID],
                },
                focused: 99,
                nextPaneId: 1,
                paneCommands: {},
            },
            { primary: 'nvim', secondary: 'htop' },
        );

        expect(manager.getActivePaneId()).toBe(PRIMARY_PANE_ID);
        expect(manager.getNextPaneId()).toBe(4);
    });

    it('supports split tab focus close and resize operations', () => {
        const manager = new PaneManager();
        manager.reset({ primary: 'nvim', secondary: '' });

        const splitPane = manager.splitFocused(SplitDirection.Vertical);
        expect(splitPane).toBeDefined();
        expect(manager.getActivePaneId()).toBe(splitPane?.id);

        const tabPane = manager.addTabFocused();
        expect(tabPane).toBeDefined();
        expect(manager.getActivePaneId()).toBe(tabPane?.id);

        const nextFocus = manager.cycleFocus();
        expect(nextFocus).not.toBeNull();

        const previousFocus = manager.cycleFocusPrevious();
        expect(previousFocus).not.toBeNull();

        expect(manager.resizeFocusedWidth(0.05)).toBe(true);

        const closed = manager.closeFocusedPane();
        expect(closed).toBeDefined();
        expect(manager.getAllPanes().some(pane => pane.id === closed?.id)).toBe(false);
    });
});