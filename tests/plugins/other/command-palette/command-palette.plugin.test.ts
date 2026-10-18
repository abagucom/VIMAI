import { describe, expect, it } from 'vitest';
import { ConfigManager } from '../../../../src/app/app-entry/config.js';
import { CommandPalettePlugin } from '../../../../plugins/command-palette/command-palette.plugin.js';

const WORKSPACE_ROOT = '/workspace';
const EMPTY_COMMANDS_LINE = '  No commands available.';
const OPEN_FILE_LABEL = 'Open File';
const OPEN_DIR_LABEL = 'Open Dir';
const ADD_FOLDER_LABEL = 'Add Folder to Workspace';
const REMOVE_FOLDER_LABEL = 'Remove Folder from Workspace';
const OPEN_WORKSPACE_LABEL = 'Open Workspace';
const OPEN_FILE_SHORTCUT = '[alt+shift+1]';
const OPEN_DIR_SHORTCUT = '[alt+shift+2]';
const ADD_FOLDER_SHORTCUT = '[alt+shift+3]';
const REMOVE_FOLDER_SHORTCUT = '[alt+shift+4]';
const OPEN_WORKSPACE_SHORTCUT = '[alt+shift+5]';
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
        expect(lines.some(line => line.includes(ADD_FOLDER_LABEL))).toBe(true);
        expect(lines.some(line => line.includes(REMOVE_FOLDER_LABEL))).toBe(true);
        expect(lines.some(line => line.includes('Remove External'))).toBe(false);
        expect(lines.some(line => line.includes(OPEN_WORKSPACE_LABEL))).toBe(true);
        expect(lines.some(line => line.includes('init_script.sh'))).toBe(true);
        expect(lines.some(line => line.includes(OPEN_FILE_SHORTCUT))).toBe(true);
        expect(lines.some(line => line.includes(OPEN_DIR_SHORTCUT))).toBe(true);
        expect(lines.some(line => line.includes(ADD_FOLDER_SHORTCUT))).toBe(true);
        expect(lines.some(line => line.includes(REMOVE_FOLDER_SHORTCUT))).toBe(true);
        expect(lines.some(line => line.includes(OPEN_WORKSPACE_SHORTCUT))).toBe(true);
        expect(lines.some(line => line.includes(NEW_TAB_LABEL))).toBe(true);
        expect(lines.some(line => line.includes(SPLIT_VERTICAL_LABEL))).toBe(false);
    });

    it('returns to the true previous view when one is recorded', () => {
        const plugin = new CommandPalettePlugin(WORKSPACE_ROOT, config);

        plugin.onViewOrderChanged?.(['command_palette', 'git']);
        plugin.setReturnViewId('search');

        expect(plugin.handleKey('', { name: 'escape' }, config)).toEqual([
            { type: 'ActivateView', payload: 'search' },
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
            { type: 'OpenExternalFolderPicker' },
        ]);
        expect(plugin.executeByIndex(3, config)).toEqual([
            { type: 'RemoveExternal' },
        ]);
        expect(plugin.executeByIndex(4, config)).toEqual([
            { type: 'OpenWorkspacePicker' },
        ]);
        const initCmds = plugin.executeByIndex(5, config);
        expect(initCmds[0].type).toBe('OpenFile');
        expect(initCmds[0].payload?.path).toContain('init_script.sh');
    });

    it('supports navigation, enter execution, activation reset, and numeric selection', () => {
        const plugin = new CommandPalettePlugin(WORKSPACE_ROOT, config);

        expect(plugin.commandLabel()).toBe('command palette');
        expect(plugin.selectedIndex()).toBe(0);

        expect(plugin.handleKey('j', { name: 'j', ctrl: false }, config)).toEqual([]);
        expect(plugin.selectedIndex()).toBe(1);

        expect(plugin.handleKey('', { name: 'enter' }, config)).toEqual([
            { type: 'OpenExternalFolderPicker' },
        ]);

        expect(plugin.handleKey('5', { name: '5' }, config)).toEqual([
            { type: 'OpenWorkspacePicker' },
        ]);
        expect(plugin.selectedIndex()).toBe(4);

        plugin.onActivated();
        expect(plugin.selectedIndex()).toBe(0);
    });

    it('executes the clicked command through handleSelect', () => {
        const plugin = new CommandPalettePlugin(WORKSPACE_ROOT, config);

        expect(plugin.handleSelect(1)).toEqual([
            { type: 'OpenExternalFolderPicker' },
        ]);
        expect(plugin.selectedIndex()).toBe(1);
    });

    it('restores state, ignores invalid executeByIndex values, and keeps handleClick/persistState inert', () => {
        const plugin = new CommandPalettePlugin('/workspace/old', config);

        plugin.restoreState('/workspace/new', {});

        expect((plugin as any).cwd).toBe('/workspace/new');
        expect(plugin.selectedIndex()).toBe(0);
        expect(plugin.executeByIndex(99, config)).toEqual([]);
        expect(plugin.handleClick({} as any, 0, 0)).toEqual([]);
        expect(plugin.persistState()).toEqual({});
    });
});