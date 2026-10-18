import {
    BuiltinPluginContext,
    PaletteExecutionPlugin,
    SidebarCommand,
    SidebarCommandType,
    PALETTE_COMMAND_TYPES,
} from '../../src/plugins-tool-read/plugins.js';
import { Config } from '../../src/app/app-entry/config.js';
import { Rect } from '../../src/system-layout/layout.js';
import { STATUS_BAR_SHORTCUT_IDS } from '../../src/system-telemetry/shortcut-groups.js';
import { CircularNavigation } from '../../src/utils/index.js';
import {
    ensureInitScript,
    INIT_SCRIPT_COMMAND_ID,
    INIT_SCRIPT_COMMAND_LABEL,
} from '../../src/app-session/terminal-init-script.js';

const OPEN_WORKSPACE_COMMAND_ID = 'open_workspace';
const OPEN_EXTERNAL_FILE_COMMAND_ID = 'open_external_file';
const OPEN_EXTERNAL_DIR_COMMAND_ID = 'open_external_dir';
const ADD_FOLDER_TO_WORKSPACE_COMMAND_ID = 'add_folder_to_workspace';
const REMOVE_FOLDER_FROM_WORKSPACE_COMMAND_ID = 'remove_folder_from_workspace';
const OPEN_EXTERNAL_FILE_COMMAND_LABEL = 'Open File';
const OPEN_EXTERNAL_DIR_COMMAND_LABEL = 'Open Dir';
const ADD_FOLDER_TO_WORKSPACE_COMMAND_LABEL = 'Add Folder to Workspace';
const REMOVE_FOLDER_FROM_WORKSPACE_COMMAND_LABEL = 'Remove Folder from Workspace';
const OPEN_WORKSPACE_COMMAND_LABEL = 'Open Workspace';

export const pluginId = 'command_palette';
export const pluginOrder = 80;

export interface CommandPaletteCommand {
    id: string;
    label: string;
    shortcutKeys: string[];
    returnToPreviousView: boolean;
    action: () => SidebarCommand[];
}

function keyToTitle(key: string): string {
    return key
        .split('_')
        .map(word => word.charAt(0).toUpperCase() + word.slice(1))
        .join(' ');
}

function shortcutIdToCommandType(id: string): SidebarCommandType | undefined {
    const pascalCase = id
        .split('_')
        .map(word => word.charAt(0).toUpperCase() + word.slice(1))
        .join('');
    const value = (SidebarCommandType as unknown as Record<string, string>)[pascalCase];
    return value as SidebarCommandType | undefined;
}

export function createBuiltinPlugin(context: BuiltinPluginContext): CommandPalettePlugin {
    return new CommandPalettePlugin(context.workspaceRoot, context.config);
}

export class CommandPalettePlugin implements PaletteExecutionPlugin {
    id = pluginId;
    label = pluginId;
    private cwd: string;
    private selected: number = 0;
    private lastConfig: Config | null = null;
    private returnViewId: string = '';

    constructor(cwd: string, config?: Config) {
        this.cwd = cwd;
        this.lastConfig = config ?? null;
    }

    private static openWorkspaceCommand(): CommandPaletteCommand {
        return {
            id: OPEN_WORKSPACE_COMMAND_ID,
            label: OPEN_WORKSPACE_COMMAND_LABEL,
            shortcutKeys: [],
            returnToPreviousView: false,
            action: () => [{ type: SidebarCommandType.OpenWorkspacePicker }],
        };
    }

    private static openExternalFileCommand(): CommandPaletteCommand {
        return {
            id: OPEN_EXTERNAL_FILE_COMMAND_ID,
            label: OPEN_EXTERNAL_FILE_COMMAND_LABEL,
            shortcutKeys: [],
            returnToPreviousView: false,
            action: () => [{ type: SidebarCommandType.OpenExternalFilePicker }],
        };
    }

    private static openExternalDirCommand(): CommandPaletteCommand {
        return {
            id: OPEN_EXTERNAL_DIR_COMMAND_ID,
            label: OPEN_EXTERNAL_DIR_COMMAND_LABEL,
            shortcutKeys: [],
            returnToPreviousView: false,
            action: () => [{ type: SidebarCommandType.OpenExternalFolderPicker }],
        };
    }

    private static addFolderToWorkspaceCommand(): CommandPaletteCommand {
        return {
            id: ADD_FOLDER_TO_WORKSPACE_COMMAND_ID,
            label: ADD_FOLDER_TO_WORKSPACE_COMMAND_LABEL,
            shortcutKeys: [],
            returnToPreviousView: false,
            action: () => [{ type: SidebarCommandType.OpenExternalFolderPicker }],
        };
    }

    private static removeFolderFromWorkspaceCommand(): CommandPaletteCommand {
        return {
            id: REMOVE_FOLDER_FROM_WORKSPACE_COMMAND_ID,
            label: REMOVE_FOLDER_FROM_WORKSPACE_COMMAND_LABEL,
            shortcutKeys: [],
            returnToPreviousView: false,
            action: () => [{ type: SidebarCommandType.RemoveExternal }],
        };
    }

    private initScriptCommand(): CommandPaletteCommand {
        return {
            id: INIT_SCRIPT_COMMAND_ID,
            label: INIT_SCRIPT_COMMAND_LABEL,
            shortcutKeys: [],
            returnToPreviousView: false,
            action: () => [{
                type: SidebarCommandType.OpenFile,
                payload: { path: ensureInitScript(this.cwd), focus: true, add_to_open_editors: true },
            }],
        };
    }

    private executeCommand(command: CommandPaletteCommand | undefined): SidebarCommand[] {
        if (!command) {
            return [];
        }

        return command.returnToPreviousView
            ? [...command.action(), ...this.buildReturnViewCommands()]
            : command.action();
    }

    private getCommands(): CommandPaletteCommand[] {
        const commands: CommandPaletteCommand[] = [
            CommandPalettePlugin.openExternalFileCommand(),
            CommandPalettePlugin.openExternalDirCommand(),
            CommandPalettePlugin.addFolderToWorkspaceCommand(),
            CommandPalettePlugin.removeFolderFromWorkspaceCommand(),
            CommandPalettePlugin.openWorkspaceCommand(),
            this.initScriptCommand(),
        ];
        if (!this.lastConfig) {
            return commands;
        }

        const raw = this.lastConfig.shortcuts as unknown as Record<string, unknown>;

        for (const [id, value] of Object.entries(raw)) {
            if (!Array.isArray(value)) {
                continue;
            }

            if (STATUS_BAR_SHORTCUT_IDS.includes(id)) {
                continue;
            }

            const commandType = shortcutIdToCommandType(id);
            if (!commandType || !PALETTE_COMMAND_TYPES.has(commandType)) {
                continue;
            }

            commands.push({
                id,
                label: keyToTitle(id),
                shortcutKeys: value as string[],
                returnToPreviousView: true,
                action: () => [{ type: commandType }],
            });
        }

        return commands;
    }

    private buildReturnViewCommands(): SidebarCommand[] {
        return this.returnViewId
            ? [{ type: SidebarCommandType.ActivateView, payload: this.returnViewId }]
            : [];
    }

    setReturnViewId(viewId: string): void {
        if (viewId && viewId !== this.id) {
            this.returnViewId = viewId;
        }
    }

    private selectCommand(index: number): SidebarCommand[] {
        const commands = this.getCommands();
        if (index < 0 || index >= commands.length) {
            return [];
        }

        this.selected = index;
        return this.executeCommand(commands[index]);
    }

    commandLabel() { return 'command palette'; }

    renderLines(_innerWidth: number): string[] {
        const commands = this.getCommands();
        const base = this.lastConfig?.shortcuts.base_shortcut ?? 'base';
        const lines: string[] = [];

        if (commands.length === 0) {
            lines.push('  No commands available.');
            return lines;
        }

        commands.forEach((cmd, index) => {
            const isSelected = index === this.selected;
            const marker = isSelected ? '> ' : '  ';
            const globalKey = `${base}+${index + 1}`;
            const specificKeys = cmd.shortcutKeys.filter(binding => binding !== globalKey);
            const shortcutLabel = specificKeys.length > 0
                ? `  [${globalKey} | ${specificKeys.join(' | ')}]`
                : `  [${globalKey}]`;

            lines.push(`${marker}${index + 1}. ${cmd.label}${shortcutLabel}`);
        });

        return lines;
    }

    selectedIndex(): number | null {
        return this.selected;
    }

    executeByIndex(index: number, config: Config): SidebarCommand[] {
        this.lastConfig = config;
        return this.selectCommand(index);
    }

    onActivated(): SidebarCommand[] {
        this.selected = 0;
        return [];
    }

    onViewOrderChanged(viewIds: string[]): void {
        if (!this.returnViewId || !viewIds.includes(this.returnViewId)) {
            this.returnViewId = viewIds.find(viewId => viewId !== this.id) ?? '';
        }
    }

    handleSelect(index: number): SidebarCommand[] {
        return this.selectCommand(index);
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        this.lastConfig = config;
        const commands = this.getCommands();

        if (key.name === 'up' || (ch === 'k' && !key.ctrl)) {
            this.selected = CircularNavigation.previous(this.selected, commands.length);
        } else if (key.name === 'down' || (ch === 'j' && !key.ctrl)) {
            this.selected = CircularNavigation.next(this.selected, commands.length);
        } else if (key.name === 'enter') {
            return this.selectCommand(this.selected);
        } else if (ch && /^[1-9]$/.test(ch)) {
            const index = parseInt(ch, 10) - 1;
            return this.selectCommand(index);
        } else if (key.name === 'escape') {
            return this.buildReturnViewCommands();
        }

        return [];
    }

    handleClick(_area: Rect, _col: number, _row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, _state: any): void {
        if (this.cwd !== cwd) {
            this.cwd = cwd;
        }
        this.selected = 0;
    }

    persistState(): any {
        return {};
    }
}
