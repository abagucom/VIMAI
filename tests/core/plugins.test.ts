import { describe, it, expect, beforeEach } from 'vitest';
import { SidebarHost, SidebarPlugin, SidebarCommand } from '../../src/core/plugins';

class MockPlugin implements SidebarPlugin {
    id = 'mock';
    label = 'Mock';
    commandLabel() { return 'mock'; }
    renderLines() { return ['mock line']; }
    handleKey() { return []; }
    handleClick() { return []; }
    restoreState() {}
    persistState() { return {}; }
}

describe('SidebarHost', () => {
    let host: SidebarHost;

    beforeEach(() => {
        host = new SidebarHost();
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
});
