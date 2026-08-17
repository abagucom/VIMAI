import path from 'path';
import fs from 'fs-extra';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { OutputPlugin } from '../../../../plugins/output/output.plugin.js';
import { SidebarHost, SidebarPlugin, clearSidebarWorkerStatsForTest, pluginLog } from '../../../../src/core/plugins/plugin-mgr/loader/plugins.js';
import { ConfigManager } from '../../../../src/app/core/entry/config.js';

class MockPlugin implements SidebarPlugin {
    constructor(public id: string, public label: string = id) { }
    commandLabel() { return this.id; }
    renderLines() { return [`${this.id} line`]; }
    handleKey() { return []; }
    handleClick() { return []; }
    restoreState() { }
    persistState() { return {}; }
}

describe('OutputPlugin', () => {
    const gitLogPath = path.join(process.cwd(), 'temp', 'git.log');
    const config = ConfigManager.defaults();

    beforeEach(() => {
        clearSidebarWorkerStatsForTest();
    });

    afterEach(async () => {
        await fs.remove(gitLogPath);
    });

    it('tracks output view ordering and selection', () => {
        const plugin = new OutputPlugin('explorer');
        plugin.onViewOrderChanged(['explorer', 'git', 'output']);

        expect(plugin.viewCount()).toBe(2);
        expect(plugin.getSelectedId()).toBe('explorer');
        expect(plugin.selectedIndex()).toBe(2);

        plugin.setSelectedById('git');
        expect(plugin.selectedIndex()).toBe(3);
        expect(plugin.getSelectedId()).toBe('git');
        expect(plugin.navigationLines()).toEqual(['  explorer', '> git']);
    });

    it('reports no selected sidebar row when there are no output views', () => {
        const plugin = new OutputPlugin('explorer');

        expect(plugin.selectedIndex()).toBeNull();
    });

    it('navigates and activates selected output view', () => {
        const plugin = new OutputPlugin('explorer');
        plugin.onViewOrderChanged(['explorer', 'git', 'output']);

        plugin.handleKey('', { name: 'down', sequence: '\u001b[B' }, config);
        expect(plugin.getSelectedId()).toBe('git');

        const commands = plugin.handleKey('', { name: 'enter', sequence: '\r' }, config);
        expect(commands).toEqual([{ type: 'ActivateView', payload: 'git' }]);
    });

    it('navigates the output pane independently using nav shortcuts', () => {
        const plugin = new OutputPlugin('explorer');
        plugin.onViewOrderChanged(['explorer', 'git', 'search', 'output']);

        const commands = plugin.handlePaneKey('', { name: 'down', sequence: '\u001b[B' }, config, 2);

        expect(commands).toEqual([]);
        expect(plugin.getSelectedId()).toBe('git');
        expect(plugin.navigationLines()).toEqual(['  explorer', '> git', '  search']);
    });

    it('focuses the logs pane from output pane open keys instead of activating the selected plugin', () => {
        const plugin = new OutputPlugin('explorer');
        plugin.onViewOrderChanged(['explorer', 'git', 'output']);

        expect(plugin.handlePaneKey('', { name: 'enter', sequence: '\r' }, config, 2)).toEqual([
            { type: 'FocusTarget', payload: 6 },
        ]);
        expect(plugin.handlePaneKey('', { name: 'right', sequence: '\u001b[C' }, config, 2)).toEqual([
            { type: 'FocusTarget', payload: 6 },
        ]);
        expect(plugin.handlePaneKey('', { name: 'l', sequence: 'l' }, config, 2)).toEqual([
            { type: 'FocusTarget', payload: 6 },
        ]);
    });

    it('updates the selected output row from pane clicks and resets logs scroll', () => {
        const plugin = new OutputPlugin('explorer');
        plugin.onViewOrderChanged(['explorer', 'git', 'search', 'output']);
        plugin.setScroll(12);

        plugin.handlePaneClick(2);

        expect(plugin.getSelectedId()).toBe('search');
        expect(plugin.scroll()).toBe(0);
        expect(plugin.navigationLines()).toEqual(['  explorer', '  git', '> search']);
    });

    it('renders logs and built-in runtime lines', () => {
        const host = new SidebarHost();
        host.registerPlugin(new MockPlugin('git'));
        host.activateView('git');
        host.renderActiveLines(80);

        pluginLog('git', 'status line');

        const plugin = new OutputPlugin('git');
        plugin.onViewOrderChanged(['git', 'output']);
        const lines = plugin.renderLines(80);

        expect(lines).toContain('Logs for: git');
        expect(lines.some(line => line.includes('status line'))).toBe(true);
        expect(lines).toContain('Runtime: built-in runtime');
        expect(lines.some(line => line.includes('Queue depth:'))).toBe(true);
        expect(plugin.selectedSummaryLines()).toContain('Selected: git');
        expect(plugin.selectedLogLines()).toContain('Logs for: git');
        expect(plugin.detailLines()).toContain('Selected: git');
    });

    it('keeps the configured number of log lines in the logs pane', () => {
        for (let index = 1; index <= 5; index += 1) {
            pluginLog('git', `line ${index}`);
        }

        const plugin = new OutputPlugin('git', 3);
        plugin.onViewOrderChanged(['git', 'output']);

        expect(plugin.selectedLogLines()).toEqual([
            'Logs for: git',
            expect.stringContaining('line 3'),
            expect.stringContaining('line 4'),
            expect.stringContaining('line 5'),
        ]);
    });
});