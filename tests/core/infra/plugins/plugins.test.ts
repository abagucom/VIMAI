import path from 'path';
import fs from 'fs-extra';
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import {
    SidebarHost,
    SidebarPlugin,
    clearPluginLog,
    clearSidebarWorkerStatsForTest,
    formatLogPath,
    getSidebarWorkerStats,
    pluginLog,
} from '../../../../src/core/plugins/plugin-mgr/loader/plugins.js';

class MockPlugin implements SidebarPlugin {
    openFiles: string[] = [];
    roots: string[] = [];
    waitUntilReady?: () => Promise<void>;

    constructor(public id: string = 'mock', public label: string = 'Mock') { }

    commandLabel() { return 'mock'; }
    renderLines() { return ['mock line']; }
    handleKey() { return []; }
    handleClick() { return []; }
    restoreState() { }
    persistState() { return {}; }
    onOpenFilesChanged(files: string[]) { this.openFiles = [...files]; }
    onRootsChanged(roots: string[]) { this.roots = [...roots]; }
}

describe('SidebarHost', () => {
    let host: SidebarHost;
    const logPath = path.join(process.cwd(), 'temp', 'sidebar-host-test.log');

    beforeEach(() => {
        host = new SidebarHost();
        clearSidebarWorkerStatsForTest();
    });

    afterEach(async () => {
        await fs.remove(logPath);
    });

    it('can register and activate plugins', () => {
        const plugin = new MockPlugin();
        host.registerPlugin(plugin);

        expect(host.getAllPluginIds()).toContain('mock');

        host.activateView('mock');
        expect(host.getActiveView()?.id).toBe('mock');
    });

    it('returns null if no active view', () => {
        expect(host.getActiveView()).toBeNull();
    });

    it('tracks workspace roots and open files', () => {
        const plugin = new MockPlugin();
        host.registerPlugin(plugin);

        host.setWorkspaceRoots(['/workspace']);
        host.trackOpenFile('/workspace/src/app.ts', true);

        expect(host.getWorkspaceRoots()).toEqual(['/workspace']);
        expect(host.hasOpenFile('/workspace/src/app.ts')).toBe(true);
        expect(plugin.roots).toEqual(['/workspace']);
        expect(plugin.openFiles).toEqual(['/workspace/src/app.ts']);
    });

    it('waits for a plugin readiness hook when available', async () => {
        const plugin = new MockPlugin();
        plugin.waitUntilReady = async () => { };
        const readySpy = vi.spyOn(plugin, 'waitUntilReady');
        host.registerPlugin(plugin);

        await host.waitForView('mock');

        expect(readySpy).toHaveBeenCalledTimes(1);
    });

    it('does not track preview opens when addToOpenEditors is false', () => {
        const plugin = new MockPlugin();
        host.registerPlugin(plugin);

        host.trackOpenFile('/workspace/src/preview.ts', false);

        expect(host.hasOpenFile('/workspace/src/preview.ts')).toBe(false);
        expect(plugin.openFiles).toEqual([]);
    });

    it('writes plugin logs to temp files', async () => {
        pluginLog('sidebar-host-test', 'hello world');

        const content = await fs.readFile(logPath, 'utf-8');
        expect(content).toContain('hello world');
    });

    it('clears plugin logs and formats workspace-relative log paths', async () => {
        pluginLog('sidebar-host-test', 'stale line');
        clearPluginLog('sidebar-host-test');

        expect(await fs.pathExists(logPath)).toBe(false);
        expect(formatLogPath('/workspace', '/workspace/src/app.ts')).toBe('src/app.ts');
        expect(formatLogPath('/workspace', '/workspace')).toBe('workspace');
        expect(formatLogPath('/workspace', '/tmp/app.ts')).toBe('/tmp/app.ts');
    });

    it('records built-in worker stats for render and key handling', async () => {
        const plugin = new MockPlugin('worker', 'worker');
        host.registerPlugin(plugin);
        host.activateView('worker');

        host.renderActiveLines(80);
        await host.handleActiveKey('x', { name: 'x' }, {} as any);

        const stats = getSidebarWorkerStats('worker');
        expect(stats).toBeDefined();
        expect(stats?.requestsHandled).toBeGreaterThanOrEqual(2);
        expect(stats?.peakQueueDepth).toBeGreaterThanOrEqual(1);
        expect(['render_lines', 'handle_key']).toContain(stats?.lastRequest);
    });
});
