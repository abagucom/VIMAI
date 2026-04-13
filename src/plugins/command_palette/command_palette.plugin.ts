import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';

export interface CommandPaletteCommand {
    id: string;
    description: string;
    shortcutKeys: string[];
    action: () => SidebarCommand[];
}

export class CommandPalettePlugin implements SidebarPlugin {
    id = 'command_palette';
    label = 'command_palette';
    private cwd: string;
    private selected: number = 0;
    private lastConfig: Config | null = null;

    constructor(cwd: string) {
        this.cwd = cwd;
    }

    private getCommands(): CommandPaletteCommand[] {
        if (!this.lastConfig) return [];
        const s = this.lastConfig.shortcuts;
        return [
            {
                id: 'save_workspace',
                description: 'Save Workspace',
                shortcutKeys: s.save_workspace || [],
                action: () => [{ type: SidebarCommandType.SaveWorkspace }],
            },
            {
                id: 'reset_layout',
                description: 'Reset Pane Layout',
                shortcutKeys: s.reset_layout || [],
                action: () => [{ type: SidebarCommandType.ResetLayout }],
            },
            {
                id: 'split_vertical',
                description: 'Split Pane Vertically',
                shortcutKeys: s.split_vertical || [],
                action: () => [{ type: SidebarCommandType.SplitVertical }],
            },
            {
                id: 'split_horizontal',
                description: 'Split Pane Horizontally',
                shortcutKeys: s.split_horizontal || [],
                action: () => [{ type: SidebarCommandType.SplitHorizontal }],
            },
            {
                id: 'focus_next',
                description: 'Focus Next Pane',
                shortcutKeys: s.focus_next || [],
                action: () => [{ type: SidebarCommandType.FocusNext }],
            },
            {
                id: 'focus_previous',
                description: 'Focus Previous Pane',
                shortcutKeys: s.focus_previous || [],
                action: () => [{ type: SidebarCommandType.FocusPrevious }],
            },
            {
                id: 'close_pane',
                description: 'Close Focused Pane',
                shortcutKeys: s.close_pane || [],
                action: () => [{ type: SidebarCommandType.ClosePane }],
            },
            {
                id: 'new_tab',
                description: 'New Tab in Focused Pane',
                shortcutKeys: s.new_tab || [],
                action: () => [{ type: SidebarCommandType.NewTab }],
            },
        ];
    }

    commandLabel() { return 'command palette'; }

    renderLines(innerWidth: number): string[] {
        const commands = this.getCommands();
        const base = this.lastConfig?.shortcuts.base_shortcut ?? 'base';
        const lines: string[] = [];
        const divider = '  ' + '─'.repeat(Math.max(10, innerWidth - 4));

        lines.push('  COMMAND PALETTE');
        lines.push(divider);
        lines.push(`  ${base}+[1-8]  Run directly from anywhere`);
        lines.push('  ↑/↓ navigate  Enter run  Esc close');
        lines.push(divider);
        lines.push('');

        if (commands.length === 0) {
            lines.push('  No commands available.');
            return lines;
        }

        commands.forEach((cmd, i) => {
            const isSelected = i === this.selected;
            const marker = isSelected ? '▶ ' : '  ';
            const globalKey = `${base}+${i + 1}`;
            // Show the command-specific shortcut if it differs from the palette item
            const specificShortcut = cmd.shortcutKeys.length > 0
                ? cmd.shortcutKeys.join(' | ')
                : '';
            const shortcutStr = specificShortcut
                ? `  [${globalKey} | ${specificShortcut}]`
                : `  [${globalKey}]`;
            lines.push(`${marker}${i + 1}. ${cmd.description}${shortcutStr}`);
        });

        lines.push('');
        lines.push(divider);
        lines.push(`  ${this.selected + 1}/${commands.length} selected`);

        return lines;
    }

    selectedIndex(): number | null {
        return this.selected;
    }

    /** Execute command at zero-based index directly (used by global base+digit shortcuts). */
    executeByIndex(index: number, config: Config): SidebarCommand[] {
        this.lastConfig = config;
        const commands = this.getCommands();
        if (index >= 0 && index < commands.length) {
            this.selected = index;
            return commands[index].action();
        }
        return [];
    }

    onActivated(): SidebarCommand[] {
        this.selected = 0;
        return [];
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        this.lastConfig = config;
        const commands = this.getCommands();

        if (key.name === 'up' || (ch === 'k' && !key.ctrl)) {
            this.selected = Math.max(0, this.selected - 1);
        } else if (key.name === 'down' || (ch === 'j' && !key.ctrl)) {
            this.selected = Math.min(commands.length - 1, this.selected + 1);
        } else if (key.name === 'enter') {
            const cmd = commands[this.selected];
            if (cmd) {
                // Execute then go back to explorer
                return [...cmd.action(), { type: SidebarCommandType.ActivateView, payload: 'explorer' }];
            }
        } else if (ch && /^[1-9]$/.test(ch)) {
            // Digit press = instantly select & execute that command
            const index = parseInt(ch, 10) - 1;
            if (index >= 0 && index < commands.length) {
                this.selected = index;
                const cmd = commands[this.selected];
                if (cmd) {
                    return [...cmd.action(), { type: SidebarCommandType.ActivateView, payload: 'explorer' }];
                }
            }
        } else if (key.name === 'escape') {
            return [{ type: SidebarCommandType.ActivateView, payload: 'explorer' }];
        }
        return [];
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
        this.cwd = cwd;
        this.selected = 0;
    }

    persistState(): any {
        return {};
    }
}
