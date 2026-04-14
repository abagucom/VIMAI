import { describe, expect, it } from 'vitest';
import { ConfigManager } from '../../../src/core/config.js';
import { CommandPalettePlugin } from '../../../plugins/command_palette/command_palette.plugin.js';

const WORKSPACE_ROOT = '/workspace';
const EMPTY_COMMANDS_LINE = '  No commands available.';
const OPEN_FILE_LABEL = 'Open File';
const OPEN_DIR_LABEL = 'Open Dir';
const REMOVE_EXTERNAL_LABEL = 'Remove External';
const OPEN_WORKSPACE_LABEL = 'Open Workspace';
const OPEN_FILE_SHORTCUT = '[alt+shift+1]';
const OPEN_DIR_SHORTCUT = '[alt+shift+2]';
const REMOVE_EXTERNAL_SHORTCUT = '[alt+shift+3]';
const OPEN_WORKSPACE_SHORTCUT = '[alt+shift+4]';
const NEW_TAB_LABEL = 'New Tab';
const SPLIT_VERTICAL_LABEL = 'Split Vertical';
const config = ConfigManager.defaults();

describe('CommandPalettePlugin', () => {
    it('renders non-status commands plus open workspace on the first draw when config is available at startup', () => {
        const plugin = new CommandPalettePlugin(WORKSPACE_ROOT, config);

        const lines = plugin.renderLines(80);

        expect(lines).not.toContain(EMPTY_COMMANDS_LINE);
        expect(lines.some(line => line.includes(OPEN_FILE_LABEL))).toBe(true);
        expect(lines.some(line => line.includes(OPEN_DIR_LABEL))).toBe(true);
        expect(lines.some(line => line.includes(REMOVE_EXTERNAL_LABEL))).toBe(true);
        expect(lines.some(line => line.includes(OPEN_WORKSPACE_LABEL))).toBe(true);
        expect(lines.some(line => line.includes(OPEN_FILE_SHORTCUT))).toBe(true);
        expect(lines.some(line => line.includes(OPEN_DIR_SHORTCUT))).toBe(true);
        expect(lines.some(line => line.includes(REMOVE_EXTERNAL_SHORTCUT))).toBe(true);
        expect(lines.some(line => line.includes(OPEN_WORKSPACE_SHORTCUT))).toBe(true);
        expect(lines.some(line => line.includes(NEW_TAB_LABEL))).toBe(true);
        expect(lines.some(line => line.includes(SPLIT_VERTICAL_LABEL))).toBe(false);
    });

    it('returns to any available non-palette view instead of hardcoding explorer', () => {
        const plugin = new CommandPalettePlugin(WORKSPACE_ROOT, config);

        plugin.onViewOrderChanged?.(['command_palette', 'git']);

        expect(plugin.handleKey('', { name: 'escape' }, config)).toEqual([
            { type: 'ActivateView', payload: 'git' },
        ]);
    });

    it('opens the explicit external and workspace picker commands without returning to the previous view', () => {
        const plugin = new CommandPalettePlugin(WORKSPACE_ROOT, config);

        plugin.onViewOrderChanged?.(['command_palette', 'git']);

        expect(plugin.executeByIndex(0, config)).toEqual([
            { type: 'OpenExternalFilePicker' },
        ]);
        expect(plugin.executeByIndex(1, config)).toEqual([
            { type: 'OpenExternalFolderPicker' },
        ]);
        expect(plugin.executeByIndex(2, config)).toEqual([
            { type: 'RemoveExternal' },
        ]);
        expect(plugin.executeByIndex(3, config)).toEqual([
            { type: 'OpenWorkspacePicker' },
        ]);
    });
});