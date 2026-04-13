import { describe, expect, it } from 'vitest';
import { ConfigManager } from '../../../src/core/config.js';
import { CommandPalettePlugin } from '../../../plugins/command_palette/command_palette.plugin.js';

const WORKSPACE_ROOT = '/workspace';
const EMPTY_COMMANDS_LINE = '  No commands available.';
const SPLIT_VERTICAL_LABEL = 'Split Vertical';
const SPLIT_VERTICAL_SHORTCUT = '[alt+shift+1 | alt+shift+v]';
const config = ConfigManager.defaults();

describe('CommandPalettePlugin', () => {
    it('renders commands on the first draw when config is available at startup', () => {
        const plugin = new CommandPalettePlugin(WORKSPACE_ROOT, config);

        const lines = plugin.renderLines(80);

        expect(lines).not.toContain(EMPTY_COMMANDS_LINE);
        expect(lines.some(line => line.includes(SPLIT_VERTICAL_LABEL))).toBe(true);
        expect(lines.some(line => line.includes(SPLIT_VERTICAL_SHORTCUT))).toBe(true);
    });

    it('returns to any available non-palette view instead of hardcoding explorer', () => {
        const plugin = new CommandPalettePlugin(WORKSPACE_ROOT, config);

        plugin.onViewOrderChanged?.(['command_palette', 'git']);

        expect(plugin.handleKey('', { name: 'escape' }, config)).toEqual([
            { type: 'ActivateView', payload: 'git' },
        ]);
    });
});