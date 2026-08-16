import type { Config } from "../config/config.js";
import {
	ensureSidebarWorkerStats,
	OutputPanePlugin,
	PaletteExecutionPlugin,
	recordSidebarRequest,
	recordSidebarRequestAsync,
	SidebarCommand,
	SidebarPlugin,
	WorkspaceShortcutPickerPlugin,
} from "./plugins-types.js";

export * from "./plugins-types.js";

export function isOutputPanePlugin(plugin: SidebarPlugin | null): plugin is OutputPanePlugin {
    return Boolean(
        plugin
        && typeof plugin.navigationLines === 'function'
        && typeof plugin.detailLines === 'function'
        && typeof plugin.scroll === 'function'
        && typeof plugin.setScroll === 'function'
        && typeof plugin.handlePaneKey === 'function'
    );
}

export function isPaletteExecutionPlugin(plugin: SidebarPlugin | null): plugin is PaletteExecutionPlugin {
    return Boolean(plugin && typeof plugin.executeByIndex === 'function');
}

export function isWorkspaceShortcutPickerPlugin(plugin: SidebarPlugin | null): plugin is WorkspaceShortcutPickerPlugin {
    return Boolean(
        plugin
        && typeof (plugin as WorkspaceShortcutPickerPlugin).beginWorkspaceShortcutSave === 'function'
        && typeof (plugin as WorkspaceShortcutPickerPlugin).beginWorkspaceShortcutOpen === 'function'
    );
}

export class SidebarHost {
    private views: Map<string, SidebarPlugin> = new Map();
    private activeViewId: string = '';
    private openFiles: Set<string> = new Set();
    private workspaceRoots: string[] = [];

    registerPlugin(plugin: SidebarPlugin) {
        this.views.set(plugin.id, plugin);
        if (!this.activeViewId) this.activeViewId = plugin.id;
        ensureSidebarWorkerStats(plugin.id, plugin.label);
        plugin.onOpenFilesChanged?.(this.openFilePaths());
        plugin.onRootsChanged?.([...this.workspaceRoots]);
        this.notifyViewOrderChanged();
    }

    getActiveView(): SidebarPlugin | null {
        return this.views.get(this.activeViewId) || null;
    }

    getActiveViewId(): string {
        return this.activeViewId;
    }

    getPlugin(id: string): SidebarPlugin | null {
        return this.views.get(id) || null;
    }

    activateView(id: string) {
        if (this.views.has(id)) {
            this.activeViewId = id;
            const view = this.getActiveView();
            return view ? recordSidebarRequest(view.id, 'on_activated', () => view.onActivated?.() || []) : [];
        }
        return [];
    }

    getAllPluginIds(): string[] {
        return Array.from(this.views.keys());
    }

    async waitForView(id: string): Promise<void> {
        await this.views.get(id)?.waitUntilReady?.();
    }

    renderActiveLines(innerWidth: number, viewportHeight?: number): string[] {
        const view = this.getActiveView();
        return view ? recordSidebarRequest(view.id, 'render_lines', () => view.renderLines(innerWidth, viewportHeight)) : [];
    }

    async handleActiveKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        const view = this.getActiveView();
        return view
            ? recordSidebarRequestAsync(view.id, 'handle_key', async () => await Promise.resolve(view.handleKey(ch, key, config)))
            : [];
    }

    persistedPluginState(): Record<string, unknown> {
        return Array.from(this.views.entries()).reduce<Record<string, unknown>>((state, [id, plugin]) => {
            state[id] = plugin.persistState();
            return state;
        }, {});
    }

    trackOpenFile(filePath: string, addToOpenEditors: boolean): void {
        if (!addToOpenEditors) {
            return;
        }

        this.openFiles.add(filePath);
        const files = this.openFilePaths();
        for (const plugin of this.views.values()) {
            plugin.onOpenFilesChanged?.(files);
        }
    }

    hasOpenFile(filePath: string): boolean {
        return this.openFiles.has(filePath);
    }

    openFilePaths(): string[] {
        return Array.from(this.openFiles);
    }

    clearOpenFiles(): void {
        this.openFiles.clear();
        const files = this.openFilePaths();
        for (const plugin of this.views.values()) {
            plugin.onOpenFilesChanged?.(files);
        }
    }

    setWorkspaceRoots(roots: string[], notifyPlugins: boolean = true): void {
        this.workspaceRoots = [...roots];
        if (!notifyPlugins) {
            return;
        }

        for (const plugin of this.views.values()) {
            plugin.onRootsChanged?.([...this.workspaceRoots]);
        }
    }

    getWorkspaceRoots(): string[] {
        return [...this.workspaceRoots];
    }

    reset(cwd: string): void {
        for (const plugin of this.views.values()) {
            plugin.restoreState(cwd, undefined);
        }
        this.activeViewId = this.getAllPluginIds()[0] || '';
        this.openFiles.clear();
        this.setWorkspaceRoots([cwd]);
    }

    private notifyViewOrderChanged(): void {
        const viewIds = this.getAllPluginIds();
        for (const plugin of this.views.values()) {
            plugin.onViewOrderChanged?.(viewIds);
        }
    }
}
