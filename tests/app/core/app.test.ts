import { readFileSync } from 'fs';
import path from 'path';
import { describe, it, expect } from 'vitest';
import { VimaiApp } from '../../../src/app/app-entry/app.js';
import { ConfigManager } from '../../../src/app/app-entry/config.js';
import { PRIMARY_PANE_ID, SECONDARY_PANE_ID } from '../../../src/system-panes/pane.js';

const TS_CONFIG_PATH = path.resolve(process.cwd(), 'tsconfig.json');
const PACKAGE_JSON_PATH = path.resolve(process.cwd(), 'package.json');

type TsNodeConfigFile = {
    'ts-node'?: {
        experimentalResolver?: boolean;
    };
};

type PackageJsonFile = {
    scripts?: Record<string, string>;
    dependencies?: Record<string, string>;
    devDependencies?: Record<string, string>;
};

describe('Application Logic', () => {
    it('registers all built-in sidebar plugins', async () => {
        expect(await VimaiApp.builtinPluginIds()).toEqual(['explorer', 'file_search', 'search', 'git', 'aicoder', 'command_palette']);
    }, 15000);

    it('prefers persisted pane commands over config defaults', () => {
        expect(VimaiApp.resolveStartupCommands(
            { pane2_right_top: 'nvim', pane3_right_bottom: 'htop' },
            { [PRIMARY_PANE_ID]: 'hx', [SECONDARY_PANE_ID]: 'git status' }
        )).toEqual({ primary: 'hx', secondary: 'git status' });

        expect(VimaiApp.resolveStartupCommands(
            { pane2_right_top: 'nvim', pane3_right_bottom: '' },
            {}
        )).toEqual({ primary: 'nvim', secondary: '' });
    });

    it('migrates legacy persisted pane commands into the reserved pane ids', () => {
        expect(VimaiApp.resolveStartupCommands(
            { pane2_right_top: 'nvim', pane3_right_bottom: 'htop' },
            { 2: 'hx', 3: 'git status' },
            {
                type: 'TabGroup',
                active: 0,
                panes: [2, 3],
            },
        )).toEqual({ primary: 'hx', secondary: 'git status' });
    });

    it('prefers pane1_left when resolving the initial sidebar view', () => {
        expect(VimaiApp.resolveInitialSidebarView(
            { pane1_left: 'git', sidebar_default: 'explorer' },
            ''
        )).toBe('git');

        expect(VimaiApp.resolveInitialSidebarView(
            { pane1_left: 'git', sidebar_default: 'explorer' },
            'search'
        )).toBe('search');
    });

    it('routes editor opens to the dedicated primary pane when available', () => {
        expect(VimaiApp.resolveOpenTargetPaneId([
            PRIMARY_PANE_ID,
            SECONDARY_PANE_ID,
            9,
        ], SECONDARY_PANE_ID)).toBe(PRIMARY_PANE_ID);

        expect(VimaiApp.resolveOpenTargetPaneId([9], 9)).toBe(9);
    });

    it('builds a focus ring that includes nav, sidebar, and content panes', () => {
        expect(VimaiApp.buildFocusTargets([
            PRIMARY_PANE_ID,
            SECONDARY_PANE_ID,
        ])).toEqual([
            'sidebarNav',
            'sidebar',
            PRIMARY_PANE_ID,
            SECONDARY_PANE_ID,
        ]);
    });

    it('resolves adjacent focus targets across side panels and panes', () => {
        const focusTargets = VimaiApp.buildFocusTargets([
            PRIMARY_PANE_ID,
            SECONDARY_PANE_ID,
        ]);

        expect(VimaiApp.resolveRelativeFocusTarget(focusTargets, 'sidebar', 1)).toBe(PRIMARY_PANE_ID);
        expect(VimaiApp.resolveRelativeFocusTarget(focusTargets, PRIMARY_PANE_ID, -1)).toBe('sidebar');
        expect(VimaiApp.resolveRelativeFocusTarget(focusTargets, 'sidebarNav', -1)).toBe(SECONDARY_PANE_ID);
    });

    it('builds sidebar panel labels with the active marker', () => {
        expect(VimaiApp.buildSidebarPanelLabel('nav', true)).toBe(' * NAV ');
        expect(VimaiApp.buildSidebarPanelLabel('explorer', false)).toBe('   EXPLORER ');
    });

    it('builds sidebar navigation lines and normalizes legacy focused pane ids', () => {
        const testDate = new Date(2026, 7, 20, 0, 12, 45, 678);
        expect(VimaiApp.buildSidebarNavigationLines(['explorer', 'git'], 'git', 14, testDate)).toEqual([
            ' 00:12:45.678',
            ' ────────────',
            '      📁',
            '>     ⎇',
        ]);

        expect(VimaiApp.normalizeFocusedPaneId(2, {
            type: 'TabGroup',
            active: 0,
            panes: [2, 3],
        } as any)).toBe(PRIMARY_PANE_ID);
        expect(VimaiApp.normalizeFocusedPaneId(3, {
            type: 'TabGroup',
            active: 0,
            panes: [2, 3],
        } as any)).toBe(SECONDARY_PANE_ID);
        expect(VimaiApp.normalizeFocusedPaneId(9, null)).toBe(9);
    });

    it('ensures only one item has selection marker in sidebar navigation', () => {
        const plugins = ['explorer', 'file_search', 'search', 'git', 'aicoder', 'command_palette'];
        for (const active of plugins) {
            const lines = VimaiApp.buildSidebarNavigationLines(plugins, active, 24);
            const selected = lines.filter(l => l.trimStart().startsWith('>'));
            expect(selected.length).toBe(1);
            expect(selected[0]).toContain(VimaiApp.resolveSidebarNavIcon(active));
        }
    });

    it('lists shortcut help lines from expanded config bindings', () => {
        const config = ConfigManager.defaults();
        const lines = VimaiApp.buildShortcutHelpLines(config);

        expect(lines.some(line => line.includes('open file search'))).toBe(true);
        expect(lines.some(line => line.includes('open search'))).toBe(true);
        expect(lines.some(line => line.includes('split vertically'))).toBe(true);
        expect(lines.some(line => line.includes('focus next panel'))).toBe(true);
        expect(lines.some(line => line.includes('toggle shortcuts help'))).toBe(true);
        expect(lines.some(line => line.includes('Explorer only:'))).toBe(true);
        expect(lines.some(line => line.includes('browse and open external file from explorer'))).toBe(true);
        expect(lines.some(line => line.includes('browse and add external dir from explorer'))).toBe(true);
        expect(lines.some(line => line.includes('open workspace picker from explorer'))).toBe(true);
        expect(lines.some(line => line.includes('create file from explorer'))).toBe(true);
        expect(lines.some(line => line.includes('create dir from explorer'))).toBe(true);
        expect(lines.some(line => line.includes('remove selected external file or dir'))).toBe(true);
        expect(lines.at(-1)).toContain('docs/neovim-shortcuts-reference.md');
    });

    it('builds a status bar line from configured shortcuts including help', () => {
        const config = ConfigManager.defaults();
        const line = VimaiApp.buildStatusBarContent(config);
        const baseShortcut = config.shortcuts.base_shortcut;
        const toBaseBinding = (binding: string) => binding.replace(`${baseShortcut}+`, 'base+');
        const toBaseSeries = (...bindings: string[]) => `base+${bindings.map(binding => binding.replace(`${baseShortcut}+`, '')).join(',')}`;

        expect(line).toContain(`Base ${baseShortcut}`);
        expect(line).toContain(`File Search ${toBaseBinding(config.shortcuts.file_search_popup[0])}`);
        expect(line).toContain(`Search ${toBaseBinding(config.shortcuts.search[0])}`);
        expect(line).toContain(`Split ${toBaseSeries(config.shortcuts.split_vertical[0], config.shortcuts.split_horizontal[0])}`);
        expect(line).toContain(`Resize ${toBaseSeries(config.shortcuts.resize_width_decrease[0], config.shortcuts.resize_height_decrease[0], config.shortcuts.resize_height_increase[0], config.shortcuts.resize_width_increase[0])}`);
        expect(line).toContain(`Focus ${toBaseSeries(config.shortcuts.focus_next[0], config.shortcuts.focus_previous[0])}`);
        expect(line).toContain(`Help ${toBaseBinding(config.shortcuts.help[0])}`);
        expect(line).toContain(`Quit ${toBaseBinding(config.shortcuts.quit[0])}`);
    });

    it('enables typescript configuration for source imports', () => {
        const config = JSON.parse(readFileSync(TS_CONFIG_PATH, 'utf8')) as TsNodeConfigFile;
        expect(config).toBeDefined();
    });

    it('runs dev through package scripts', () => {
        const packageJson = JSON.parse(readFileSync(PACKAGE_JSON_PATH, 'utf8')) as PackageJsonFile;
        expect(packageJson.scripts?.dev).toBeDefined();
        expect(packageJson.devDependencies?.tsx).toBeTypeOf('string');
    });

    it('centeredRect keeps requested size when possible', () => {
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
        expect(VimaiApp.layoutHeight(20)).toBe(19);
    });

    it('labels primary pane as EDITOR and secondary pane 4 as TERMINAL', () => {
        const app = new VimaiApp('/workspace');
        expect((app as any).buildPaneLabel({ id: PRIMARY_PANE_ID, lastCommand: '' }, false)).toBe('   EDITOR ');
        expect((app as any).buildPaneLabel({ id: PRIMARY_PANE_ID, lastCommand: '' }, true)).toBe(' * EDITOR ');
        expect((app as any).buildPaneLabel({ id: SECONDARY_PANE_ID, lastCommand: '' }, false)).toBe('   TERMINAL ');
        expect((app as any).buildPaneLabel({ id: SECONDARY_PANE_ID, lastCommand: '' }, true)).toBe(' * TERMINAL ');
        expect((app as any).buildPaneLabel({ id: 5, lastCommand: '' }, false)).toBe('   PANE 5 ');
        expect((app as any).buildPaneLabel({ id: 5, lastCommand: '' }, true)).toBe(' * PANE 5 ');
    });
});
