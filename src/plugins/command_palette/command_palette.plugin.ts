import { SidebarPlugin, SidebarCommand, SidebarCommandType, PALETTE_COMMAND_TYPES } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';

const DEFAULT_RETURN_VIEW_ID = 'explorer';

export interface CommandPaletteCommand {
    id: string;
    label: string;
    shortcutKeys: string[];
    action: () => SidebarCommand[];
}

/**
 * Convert a snake_case shortcut key to Title Case display label.
 * e.g. "reset_layout" → "Reset Layout"
 */
function keyToTitle(key: string): string {
    return key
        .split('_')
        .map(word => word.charAt(0).toUpperCase() + word.slice(1))
        .join(' ');
}

/**
 * Derive SidebarCommandType from a snake_case shortcut key by converting
 * to PascalCase and looking it up on the enum object.
 * e.g. "reset_layout" → "ResetLayout" → SidebarCommandType.ResetLayout
 * Returns undefined if no matching enum value exists.
 */
function shortcutIdToCommandType(id: string): SidebarCommandType | undefined {
    const pascalCase = id
        .split('_')
        .map(word => word.charAt(0).toUpperCase() + word.slice(1))
        .join('');
    const value = (SidebarCommandType as unknown as Record<string, string>)[pascalCase];
    return value as SidebarCommandType | undefined;
}

export class CommandPalettePlugin implements SidebarPlugin {
    id = 'command_palette';
    label = 'command_palette';
    private cwd: string;
    private selected: number = 0;
    private lastConfig: Config | null = null;

    constructor(cwd: string, config?: Config) {
        this.cwd = cwd;
        this.lastConfig = config ?? null;
    }

    /**
     * Build the command list dynamically from config.shortcuts.
     *
     * For each shortcut key in vimai.toml:
     *   1. Convert its name to PascalCase → look up SidebarCommandType
     *   2. Keep it only if the type exists AND is in PALETTE_COMMAND_TYPES
     *   3. Display name & keybinding come entirely from config — nothing hardcoded
     *
     * Order follows the order shortcuts appear in vimai.toml (config key order).
     */
    private getCommands(): CommandPaletteCommand[] {
        if (!this.lastConfig) return [];

        const raw = this.lastConfig.shortcuts as unknown as Record<string, unknown>;
        const commands: CommandPaletteCommand[] = [];

        for (const [id, value] of Object.entries(raw)) {
            // Skip non-array values (e.g. base_shortcut is a string)
            if (!Array.isArray(value)) continue;

            const commandType = shortcutIdToCommandType(id);
            if (!commandType || !PALETTE_COMMAND_TYPES.has(commandType)) continue;

            commands.push({
                id,
                label: keyToTitle(id),
                shortcutKeys: value as string[],
                action: () => [{ type: commandType }],
            });
        }

        return commands;
    }

    commandLabel() { return 'command palette'; }

    renderLines(innerWidth: number): string[] {
        const commands = this.getCommands();
        const base = this.lastConfig?.shortcuts.base_shortcut ?? 'base';
        const rangeStr = commands.length > 1 ? `1-${commands.length}` : '1';
        const lines: string[] = [];
        const divider = '  ' + '─'.repeat(Math.max(10, innerWidth - 4));

        lines.push('  COMMAND PALETTE');
        lines.push(divider);
        lines.push(`  ${base}+[${rangeStr}]  Run directly from anywhere`);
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

            // Show command's own shortcuts, filtering out the base+N global key
            // to avoid redundancy. Join only if there is more than nothing left.
            const specificKeys = cmd.shortcutKeys.filter(k => k !== globalKey);
            const shortcutStr = specificKeys.length > 0
                ? `  [${globalKey} | ${specificKeys.join(' | ')}]`
                : `  [${globalKey}]`;

            lines.push(`${marker}${i + 1}. ${cmd.label}${shortcutStr}`);
        });

        lines.push('');
        lines.push(divider);
        lines.push(`  ${this.selected + 1}/${commands.length} selected`);

        return lines;
    }

    selectedIndex(): number | null {
        return this.selected;
    }

    /** Execute command at zero-based index (used by global base+digit shortcuts). */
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
                return [...cmd.action(), { type: SidebarCommandType.ActivateView, payload: DEFAULT_RETURN_VIEW_ID }];
            }
        } else if (ch && /^[1-9]$/.test(ch)) {
            const index = parseInt(ch, 10) - 1;
            if (index >= 0 && index < commands.length) {
                this.selected = index;
                const cmd = commands[this.selected];
                if (cmd) {
                    return [...cmd.action(), { type: SidebarCommandType.ActivateView, payload: DEFAULT_RETURN_VIEW_ID }];
                }
            }
        } else if (key.name === 'escape') {
            return [{ type: SidebarCommandType.ActivateView, payload: DEFAULT_RETURN_VIEW_ID }];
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
