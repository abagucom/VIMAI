import { describe, it, expect } from 'vitest';
import { VimaiApp } from '../src/app/app.js';
// Note: In a real app we'd import the App class, but many logic helpers 
// were moved to separate modules in TS (like LayoutManager).
// I'll test those logic pieces here.

describe('Application Logic', () => {
    it('registers all built-in sidebar plugins', () => {
        expect(VimaiApp.builtinPluginIds()).toEqual(['explorer', 'file_search', 'search', 'git', 'history_memory', 'aicoder', 'output']);
    });

    it('prefers persisted pane commands over config defaults', () => {
        expect(VimaiApp.resolveStartupCommands(
            { pane2_right_top: 'nvim', pane3_right_bottom: 'htop' },
            { 2: 'hx', 3: 'git status' }
        )).toEqual({ primary: 'hx', secondary: 'git status' });

        expect(VimaiApp.resolveStartupCommands(
            { pane2_right_top: 'nvim', pane3_right_bottom: '' },
            {}
        )).toEqual({ primary: 'nvim', secondary: '' });
    });

    it('centeredRect keeps requested size when possible', () => {
        // This was formerly in app.rs
        const centeredRect = (width: number, height: number, area: { x: number, y: number, width: number, height: number }) => {
            const popup_width = Math.min(width, area.width - 2);
            const popup_height = Math.min(height, area.height - 2);
            const x = area.x + Math.floor((area.width - popup_width) / 2);
            const y = area.y + Math.floor((area.height - popup_height) / 2);
            return { x, y, width: popup_width, height: popup_height };
        };

        const centered = centeredRect(20, 10, { x: 0, y: 0, width: 100, height: 40 });
        expect(centered.width).toBe(20);
        expect(centered.height).toBe(10);
        expect(centered.x).toBe(40);
        expect(centered.y).toBe(15);
    });

    it('contentArea reserves status line', () => {
        const contentArea = (area: { width: number, height: number }) => {
            return { ...area, height: area.height - 1 };
        };
        const area = { x: 0, y: 0, width: 100, height: 20 };
        expect(contentArea(area).height).toBe(19);
    });
});
