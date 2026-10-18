import blessed from 'blessed';
import { PtyManager } from '../session-pty/pty.manager.js';
import { Pane, PaneId, PaneManager, PRIMARY_PANE_ID, SECONDARY_PANE_ID } from '../system-panes/pane.js';
import { NeovimService } from '../session-jobs/neovim.service.js';
import { processSwapFiles } from '../utils/fs/swap-file.js';
import { RunCommandPayload, SidebarHost } from '../plugins-tool-read/plugins.js';
import {
    EXPLORER_EDITOR_REFRESH_DEBOUNCE_MS,
    EXPLORER_PLUGIN_ID,
    PaneBoxElement,
    PtySession,
    RefreshableSidebarPlugin,
    resolveOpenTargetPaneId,
} from '../app-layout/navigation-utils.js';
import { buildTerminalPaneCommand, outputLooksLikeShellFallback } from './terminal-command.js';
import { executeTerminalInitScript } from './terminal-init-script.js';
import { Config } from '../app/app-entry/config.js';

export interface PaneSessionContext {
    ptyManager: PtyManager;
    paneManager: PaneManager;
    sidebarHost: SidebarHost;
    screen: blessed.Widgets.Screen;
    helpBox: blessed.Widgets.BoxElement;
    paneBoxes: Map<PaneId, PaneBoxElement>;
    panePtys: Map<PaneId, PtySession>;
    shellFallbackPaneIds: Set<PaneId>;
    getLaunchCwd: () => string;
    getConfig: () => Config | null;
    getStartupCommands: () => { primary: string; secondary: string };
    isHelpVisible: () => boolean;
    ensurePaneBox: (pane: Pane) => PaneBoxElement;
    appendPaneOutput: (box: PaneBoxElement, data: string) => void;
    syncPaneLayout: (focus: boolean) => void;
    refreshSidebar: () => void;
}

export class PaneSessionManager {
    private pendingExplorerRefreshTimeout: NodeJS.Timeout | null = null;
    private ptyRenderScheduled = false;
    private ptyHasPendingRender = false;
    private ptyRenderTimer: NodeJS.Timeout | null = null;
    private lastPtyRenderTime = 0;
    private static readonly PTY_RENDER_THROTTLE_MS = 10;

    constructor(private ctx: PaneSessionContext) {}

    schedulePtyScreenRender(): void {
        if (this.ptyRenderScheduled) {
            this.ptyHasPendingRender = true;
            return;
        }

        const now = Date.now();
        const elapsed = now - this.lastPtyRenderTime;

        const performRender = () => {
            this.ptyRenderScheduled = false;
            this.ptyRenderTimer = null;
            this.lastPtyRenderTime = Date.now();
            if (this.ctx.isHelpVisible()) {
                this.ctx.helpBox.setFront();
            }
            this.ctx.screen.render();
            if (this.ptyHasPendingRender) {
                this.ptyHasPendingRender = false;
                this.schedulePtyScreenRender();
            }
        };

        this.ptyRenderScheduled = true;
        if (elapsed >= PaneSessionManager.PTY_RENDER_THROTTLE_MS) {
            setImmediate(performRender);
        } else {
            this.ptyRenderTimer = setTimeout(performRender, PaneSessionManager.PTY_RENDER_THROTTLE_MS - elapsed);
        }
    }

    startPaneSession(pane: Pane): void {
        if (this.ctx.panePtys.has(pane.id)) {
            return;
        }

        this.spawnPaneSession(pane, pane.lastCommand);
    }

    spawnPaneSession(pane: Pane, startupCommand: string): PtySession {
        const pty = this.ctx.ptyManager.spawn(this.ctx.getLaunchCwd(), startupCommand);
        this.ctx.shellFallbackPaneIds.delete(pane.id);
        this.ctx.panePtys.set(pane.id, pty);

        if (pane.id !== PRIMARY_PANE_ID && !NeovimService.isLaunchCommand(startupCommand)) {
            executeTerminalInitScript(pty, this.ctx.getLaunchCwd());
        }

        pty.onData((data: string) => {
            pane.addData(data);
            if (NeovimService.isLaunchCommand(pane.lastCommand) && !this.ctx.shellFallbackPaneIds.has(pane.id) && data.length < 500 && outputLooksLikeShellFallback(data)) {
                this.ctx.shellFallbackPaneIds.add(pane.id);
            }
            const box = this.ctx.paneBoxes.get(pane.id) ?? this.ctx.ensurePaneBox(pane);
            this.ctx.appendPaneOutput(box, data);
            this.scheduleExplorerRefreshFromEditor(pane);
            this.schedulePtyScreenRender();
        });

        pty.onExit?.(() => {
            if (this.ctx.panePtys.get(pane.id) === pty) {
                this.ctx.panePtys.delete(pane.id);
            }

            this.ctx.shellFallbackPaneIds.delete(pane.id);
            if (this.ptyRenderTimer) {
                clearTimeout(this.ptyRenderTimer);
                this.ptyRenderTimer = null;
            }
            this.ptyRenderScheduled = false;
            this.ptyHasPendingRender = false;
            this.ctx.screen.render();
        });

        return pty;
    }

    scheduleExplorerRefreshFromEditor(pane: Pane | undefined): void {
        if (!pane || !NeovimService.isLaunchCommand(pane.lastCommand) || this.ctx.sidebarHost.getActiveViewId() !== EXPLORER_PLUGIN_ID) {
            return;
        }

        if (this.pendingExplorerRefreshTimeout) {
            clearTimeout(this.pendingExplorerRefreshTimeout);
        }

        this.pendingExplorerRefreshTimeout = setTimeout(() => {
            this.pendingExplorerRefreshTimeout = null;
            void this.refreshExplorerFromEditor();
        }, EXPLORER_EDITOR_REFRESH_DEBOUNCE_MS);
    }

    async refreshExplorerFromEditor(): Promise<void> {
        if (this.ctx.sidebarHost.getActiveViewId() !== EXPLORER_PLUGIN_ID) {
            return;
        }

        const explorerPlugin = this.ctx.sidebarHost.getPlugin(EXPLORER_PLUGIN_ID) as RefreshableSidebarPlugin | null;
        await explorerPlugin?.refresh?.();

        if (this.ctx.sidebarHost.getActiveViewId() === EXPLORER_PLUGIN_ID) {
            this.ctx.refreshSidebar();
        }
    }

    restartPaneSession(pane: Pane, startupCommand: string, focus: boolean): void {
        pane.clear();
        this.disposePaneSession(pane.id);
        this.spawnPaneSession(pane, startupCommand);
        this.ctx.syncPaneLayout(focus);
    }

    disposePaneSession(paneId: PaneId): void {
        const pty = this.ctx.panePtys.get(paneId);
        pty?.kill?.();
        this.ctx.panePtys.delete(paneId);
        this.ctx.shellFallbackPaneIds.delete(paneId);

        const box = this.ctx.paneBoxes.get(paneId);
        box?.destroy();
        this.ctx.paneBoxes.delete(paneId);
    }

    disposeAllPaneSessions(): void {
        if (this.pendingExplorerRefreshTimeout) {
            clearTimeout(this.pendingExplorerRefreshTimeout);
            this.pendingExplorerRefreshTimeout = null;
        }

        for (const paneId of Array.from(this.ctx.panePtys.keys())) {
            this.disposePaneSession(paneId);
        }
    }

    shouldRestartNeovimPane(paneId: PaneId, buffer: string[]): boolean {
        return !this.ctx.panePtys.has(paneId)
            || this.ctx.shellFallbackPaneIds.has(paneId)
            || outputLooksLikeShellFallback(buffer.slice(-10).join(''));
    }

    openFileInTargetPane(filePath: string, focus: boolean, addToOpenEditors: boolean): void {
        const config = this.ctx.getConfig();
        const launchCwd = this.ctx.getLaunchCwd();
        const swapAction = config?.explorer.swap_file_action ?? 'delete';
        processSwapFiles(filePath, swapAction, launchCwd);

        const targetPaneId = resolveOpenTargetPaneId(
            this.ctx.paneManager.getAllPanes().map((pane: Pane) => pane.id),
            this.ctx.paneManager.getActivePaneId(),
        );
        const pane = targetPaneId === null ? undefined : this.ctx.paneManager.getPane(targetPaneId);
        if (!pane) {
            return;
        }

        if (NeovimService.isLaunchCommand(pane.lastCommand) && this.shouldRestartNeovimPane(pane.id, pane.buffer)) {
            const reopenCommand = NeovimService.buildOpenCommand(pane.lastCommand, filePath);
            this.restartPaneSession(pane, reopenCommand, focus);
            return;
        }

        const pty = this.ctx.panePtys.get(pane.id);
        if (!pty) {
            const reopenBaseCommand = NeovimService.isLaunchCommand(pane.lastCommand)
                ? pane.lastCommand
                : this.ctx.getStartupCommands().primary;
            const reopenCommand = NeovimService.buildOpenCommand(reopenBaseCommand, filePath);
            this.restartPaneSession(pane, reopenCommand, focus);
            return;
        }

        if (NeovimService.isLaunchCommand(pane.lastCommand)) {
            const paneCommand = NeovimService.buildPaneOpenCommand(filePath, addToOpenEditors);
            pty.write(`${paneCommand}\r`);
        } else {
            const openCommand = NeovimService.buildOpenCommand(this.ctx.getStartupCommands().primary, filePath);
            pty.write(`${openCommand}\r`);
        }

        if (focus) {
            this.ctx.paneManager.setActivePane(pane.id);
            this.ctx.syncPaneLayout(true);
        }
    }

    runCommandInTerminalPane(payload: RunCommandPayload): void {
        const pane = this.resolveRunCommandPane(payload.paneId);
        if (!pane) {
            return;
        }

        const pty = this.ensureRunCommandPane(pane);
        if (!pty) {
            return;
        }

        const command = buildTerminalPaneCommand(payload.command, payload.cwd);
        if (!command) {
            return;
        }

        pty.write(`${command}\r`);
        if (payload.focus !== false) {
            this.ctx.paneManager.setActivePane(pane.id);
            this.ctx.syncPaneLayout(true);
        }
    }

    resolveRunCommandPane(preferredPaneId?: PaneId): Pane | null {
        if (typeof preferredPaneId === 'number') {
            const preferredPane = this.ctx.paneManager.getPane(preferredPaneId);
            if (preferredPane) {
                return preferredPane;
            }
        }

        const secondaryPane = this.ctx.paneManager.getPane(SECONDARY_PANE_ID);
        if (secondaryPane) {
            return secondaryPane;
        }

        const candidates = this.ctx.paneManager.getAllPanes();
        return candidates.find((candidate: Pane) => candidate.id !== PRIMARY_PANE_ID) ?? candidates[0] ?? null;
    }

    ensureRunCommandPane(pane: Pane): PtySession | null {
        const hasPty = this.ctx.panePtys.has(pane.id);
        if (hasPty && !NeovimService.isLaunchCommand(pane.lastCommand)) {
            return this.ctx.panePtys.get(pane.id) ?? null;
        }

        pane.lastCommand = '';
        if (hasPty) {
            this.restartPaneSession(pane, '', false);
        } else {
            this.startPaneSession(pane);
        }

        return this.ctx.panePtys.get(pane.id) ?? null;
    }
}
