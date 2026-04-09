import { KeyCode, KeyModifiers } from 'blessed';
import { Config } from './config.js';
import { Rect } from './layout.js';

export enum SidebarCommandType {
    ActivateView = 'ActivateView',
    OpenFile = 'OpenFile',
    RunCommand = 'RunCommand',
    SetStatus = 'SetStatus',
    ClearStatus = 'ClearStatus',
    SetError = 'SetError',
    ClearError = 'ClearError',
    FocusTarget = 'FocusTarget',
    SetWorkspacePath = 'SetWorkspacePath',
}

export interface SidebarCommand {
    type: SidebarCommandType;
    payload?: any;
}

export interface SidebarPlugin {
    id: string;
    label: string;
    commandLabel(): string;
    renderLines(innerWidth: number): string[];
    handleKey(ch: string, key: any, config: Config): SidebarCommand[] | Promise<SidebarCommand[]>;
    handleClick(area: Rect, col: number, row: number): SidebarCommand[];
    restoreState(cwd: string, state: any): void;
    persistState(): any;
    onActivated?(): SidebarCommand[];
}

export class SidebarHost {
    private views: Map<string, SidebarPlugin> = new Map();
    private activeViewId: string = '';

    registerPlugin(plugin: SidebarPlugin) {
        this.views.set(plugin.id, plugin);
        if (!this.activeViewId) this.activeViewId = plugin.id;
    }

    getActiveView(): SidebarPlugin | null {
        return this.views.get(this.activeViewId) || null;
    }

    activateView(id: string) {
        if (this.views.has(id)) {
            this.activeViewId = id;
            return this.getActiveView()?.onActivated?.() || [];
        }
        return [];
    }

    getAllPluginIds(): string[] {
        return Array.from(this.views.keys());
    }
}
