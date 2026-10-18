import {
    BuiltinPluginContext,
    SidebarCommand,
    SidebarCommandType,
    SidebarPlugin,
} from '../../src/plugins-tool-read/plugins.js';
import { Config } from '../../src/app/app-entry/config.js';
import { Rect } from '../../src/system-layout/layout.js';
import { CircularNavigation } from '../../src/utils/index.js';

export const pluginId = 'layout';
export const pluginOrder = 50;

export interface LayoutActionItem {
    id: string;
    label: string;
    shortcut: string;
    commandType: SidebarCommandType;
}

export const LAYOUT_ACTIONS: LayoutActionItem[] = [
    { id: 'split_vertical', label: 'Split Pane Vertically', shortcut: 'Ctrl+W v', commandType: SidebarCommandType.SplitVertical },
    { id: 'split_horizontal', label: 'Split Pane Horizontally', shortcut: 'Ctrl+W s', commandType: SidebarCommandType.SplitHorizontal },
    { id: 'close_pane', label: 'Close Pane', shortcut: 'Ctrl+W c', commandType: SidebarCommandType.ClosePane },
    { id: 'new_tab', label: 'New Tab', shortcut: 'Ctrl+W t', commandType: SidebarCommandType.NewTab },
    { id: 'resize_width_increase', label: 'Increase Pane Width', shortcut: 'Alt+Shift+l', commandType: SidebarCommandType.ResizeWidthIncrease },
    { id: 'resize_width_decrease', label: 'Decrease Pane Width', shortcut: 'Alt+Shift+h', commandType: SidebarCommandType.ResizeWidthDecrease },
    { id: 'resize_height_increase', label: 'Increase Pane Height', shortcut: 'Alt+Shift+k', commandType: SidebarCommandType.ResizeHeightIncrease },
    { id: 'resize_height_decrease', label: 'Decrease Pane Height', shortcut: 'Alt+Shift+j', commandType: SidebarCommandType.ResizeHeightDecrease },
    { id: 'reset_layout', label: 'Reset Layout', shortcut: 'Alt+Shift+r', commandType: SidebarCommandType.ResetLayout },
];

export function createBuiltinPlugin(_context: BuiltinPluginContext): LayoutPlugin {
    return new LayoutPlugin();
}

export class LayoutPlugin implements SidebarPlugin {
    id = pluginId;
    label = pluginId;
    private selected: number = 0;
    readonly actions: LayoutActionItem[] = [...LAYOUT_ACTIONS];

    commandLabel(): string {
        return 'Layout';
    }

    renderLines(_innerWidth: number): string[] {
        const lines: string[] = [];
        this.actions.forEach((action, index) => {
            const isSelected = index === this.selected;
            const marker = isSelected ? '> ' : '  ';
            const shortcutLabel = action.shortcut ? `  [${action.shortcut}]` : '';
            lines.push(`${marker}${index + 1}. ${action.label}${shortcutLabel}`);
        });
        return lines;
    }

    selectedIndex(): number | null {
        return this.selected;
    }

    executeByIndex(index: number, _config?: Config): SidebarCommand[] {
        return this.selectAction(index);
    }

    onActivated(): SidebarCommand[] {
        return [];
    }

    handleSelect(index: number): SidebarCommand[] {
        return this.selectAction(index);
    }

    handleKey(ch: string, key: any, _config: Config): SidebarCommand[] {
        if (key.name === 'up' || (ch === 'k' && !key.ctrl)) {
            this.selected = CircularNavigation.previous(this.selected, this.actions.length);
        } else if (key.name === 'down' || (ch === 'j' && !key.ctrl)) {
            this.selected = CircularNavigation.next(this.selected, this.actions.length);
        } else if (key.name === 'enter') {
            return this.selectAction(this.selected);
        } else if (ch && /^[1-9]$/.test(ch)) {
            const index = parseInt(ch, 10) - 1;
            return this.selectAction(index);
        }

        return [];
    }

    handleClick(_area: Rect, _col: number, row: number): SidebarCommand[] {
        return this.selectAction(row);
    }

    restoreState(_cwd: string, state: any): void {
        if (state && typeof state.selected === 'number') {
            this.selected = state.selected;
        } else {
            this.selected = 0;
        }
    }

    persistState(): any {
        return { selected: this.selected };
    }

    private selectAction(index: number): SidebarCommand[] {
        if (index < 0 || index >= this.actions.length) {
            return [];
        }
        this.selected = index;
        return [{ type: this.actions[index].commandType }];
    }
}
