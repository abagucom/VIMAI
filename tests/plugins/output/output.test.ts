import path from 'path';
import fs from 'fs-extra';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { OutputPlugin } from '../../../src/plugins/output/output.plugin.js';
import { SidebarHost, SidebarPlugin, clearSidebarWorkerStatsForTest, pluginLog } from '../../../src/core/plugins.js';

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

        plugin.setSelectedById('git');
        expect(plugin.selectedIndex()).toBe(1);
        expect(plugin.getSelectedId()).toBe('git');
    });

    it('navigates and activates selected output view', () => {
        const plugin = new OutputPlugin('explorer');
        plugin.onViewOrderChanged(['explorer', 'git', 'output']);

        plugin.handleKey('', { name: 'down' }, {} as any);
        expect(plugin.getSelectedId()).toBe('git');

        const commands = plugin.handleKey('', { name: 'enter' }, {} as any);
        expect(commands).toEqual([{ type: 'ActivateView', payload: 'git' }]);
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
    });
});