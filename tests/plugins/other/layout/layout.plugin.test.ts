import { describe, expect, it } from 'vitest';
import { LayoutPlugin, LAYOUT_ACTIONS } from '../../../../plugins/layout/layout.plugin.js';
import { SidebarCommandType } from '../../../../src/plugins-tool-read/plugins.js';
import { ConfigManager } from '../../../../src/app/app-entry/config.js';

describe('LayoutPlugin', () => {
    const config = ConfigManager.defaults();

    it('initializes with default layout actions', () => {
        const plugin = new LayoutPlugin();
        expect(plugin.id).toBe('layout');
        expect(plugin.label).toBe('layout');
        expect(plugin.commandLabel()).toBe('Layout');
        expect(plugin.actions.length).toBe(9);
    });

    it('renders all 9 layout buttons with markers and shortcuts', () => {
        const plugin = new LayoutPlugin();
        const lines = plugin.renderLines(80);

        expect(lines.length).toBe(9);
        expect(lines[0]).toContain('> 1. Split Pane Vertically');
        expect(lines[0]).toContain('[Ctrl+W v]');
        expect(lines[1]).toContain('  2. Split Pane Horizontally');
        expect(lines[1]).toContain('[Ctrl+W s]');
        expect(lines[2]).toContain('  3. Close Pane');
        expect(lines[2]).toContain('[Ctrl+W c]');
        expect(lines[3]).toContain('  4. New Tab');
        expect(lines[3]).toContain('[Ctrl+W t]');
        expect(lines[4]).toContain('  5. Increase Pane Width');
        expect(lines[4]).toContain('[Alt+Shift+l]');
        expect(lines[5]).toContain('  6. Decrease Pane Width');
        expect(lines[5]).toContain('[Alt+Shift+h]');
        expect(lines[6]).toContain('  7. Increase Pane Height');
        expect(lines[6]).toContain('[Alt+Shift+k]');
        expect(lines[7]).toContain('  8. Decrease Pane Height');
        expect(lines[7]).toContain('[Alt+Shift+j]');
        expect(lines[8]).toContain('  9. Reset Layout');
        expect(lines[8]).toContain('[Alt+Shift+r]');
    });

    it('dispatches the correct SidebarCommandType on selection', () => {
        const plugin = new LayoutPlugin();

        expect(plugin.executeByIndex(0, config)).toEqual([{ type: SidebarCommandType.SplitVertical }]);
        expect(plugin.executeByIndex(1, config)).toEqual([{ type: SidebarCommandType.SplitHorizontal }]);
        expect(plugin.executeByIndex(2, config)).toEqual([{ type: SidebarCommandType.ClosePane }]);
        expect(plugin.executeByIndex(3, config)).toEqual([{ type: SidebarCommandType.NewTab }]);
        expect(plugin.executeByIndex(4, config)).toEqual([{ type: SidebarCommandType.ResizeWidthIncrease }]);
        expect(plugin.executeByIndex(5, config)).toEqual([{ type: SidebarCommandType.ResizeWidthDecrease }]);
        expect(plugin.executeByIndex(6, config)).toEqual([{ type: SidebarCommandType.ResizeHeightIncrease }]);
        expect(plugin.executeByIndex(7, config)).toEqual([{ type: SidebarCommandType.ResizeHeightDecrease }]);
        expect(plugin.executeByIndex(8, config)).toEqual([{ type: SidebarCommandType.ResetLayout }]);
    });

    it('supports circular keyboard navigation and number shortcuts', () => {
        const plugin = new LayoutPlugin();

        // Down navigates to next item
        plugin.handleKey('j', { name: 'down' }, config);
        expect(plugin.selectedIndex()).toBe(1);

        // Up navigates back
        plugin.handleKey('k', { name: 'up' }, config);
        expect(plugin.selectedIndex()).toBe(0);

        // Up from top wraps to bottom
        plugin.handleKey('', { name: 'up' }, config);
        expect(plugin.selectedIndex()).toBe(8);

        // Enter triggers current item (ResetLayout)
        const enterCmds = plugin.handleKey('', { name: 'enter' }, config);
        expect(enterCmds).toEqual([{ type: SidebarCommandType.ResetLayout }]);

        // Direct number key triggers item
        const numCmds = plugin.handleKey('1', {}, config);
        expect(numCmds).toEqual([{ type: SidebarCommandType.SplitVertical }]);
        expect(plugin.selectedIndex()).toBe(0);
    });

    it('handles mouse click selection by row index', () => {
        const plugin = new LayoutPlugin();
        const cmds = plugin.handleClick({} as any, 0, 3);
        expect(cmds).toEqual([{ type: SidebarCommandType.NewTab }]);
        expect(plugin.selectedIndex()).toBe(3);
    });

    it('persists and restores selection state', () => {
        const plugin = new LayoutPlugin();
        plugin.executeByIndex(4, config);
        const state = plugin.persistState();
        expect(state).toEqual({ selected: 4 });

        const newPlugin = new LayoutPlugin();
        newPlugin.restoreState('/workspace', state);
        expect(newPlugin.selectedIndex()).toBe(4);
    });
});

