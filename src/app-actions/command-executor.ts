import * as path from 'path';
import fs from 'fs-extra';
import {
    formatLogPath,
    isPaletteExecutionPlugin,
    pluginLog,
    RunCommandPayload,
    SidebarCommand,
    SidebarCommandType,
    SidebarHost,
} from '../plugins-tool-read/plugins.js';
import {
    COMMAND_PALETTE_PLUGIN_ID,
    DEFAULT_WORKSPACE_BROWSER_PATH,
    FocusTarget,
    SIDEBAR_FOCUS_TARGET,
    SIDEBAR_NAV_FOCUS_TARGET,
} from '../app-layout/navigation-utils.js';
import { SplitDirection } from '../system-layout/layout.js';
import { PANE_HEIGHT_RESIZE_STEP, PANE_WIDTH_RESIZE_STEP } from '../system-panes/pane.js';
import { PaneBoxManager } from '../app-layout/pane-box-manager.js';
import { PaneSessionManager } from '../app-session/pane-session-manager.js';
import { WorkspaceHandler } from './workspace-handler.js';
import { Config } from '../app/app-entry/config.js';

export function formatLogFilePath(baseDir: string, targetPath: string): string {
    return formatLogPath(baseDir || process.cwd(), targetPath);
}

export function logSidebarCommand(baseDir: string, sourceViewId: string, command: SidebarCommand): void {
    if (!sourceViewId) return;

    switch (command.type) {
        case SidebarCommandType.OpenFile:
            if (command.payload?.path) {
                const filePath = formatLogFilePath(baseDir, command.payload.path);
                const lineSuffix = typeof command.payload.line_number === 'number' ? `:${command.payload.line_number}` : '';
                const action = command.payload.focus === false ? 'previewed' : 'opened';
                pluginLog(sourceViewId, `${filePath}${lineSuffix} ${action}`);
            }
            break;
        case SidebarCommandType.SetWorkspacePath:
            if (typeof command.payload === 'string') {
                pluginLog(sourceViewId, `changed root to ${formatLogFilePath(baseDir, command.payload)}`);
            }
            break;
        case SidebarCommandType.SetStatus:
            if (command.payload) pluginLog(sourceViewId, String(command.payload));
            break;
        case SidebarCommandType.SetError:
            if (command.payload) pluginLog(sourceViewId, `Error: ${String(command.payload)}`);
            break;
        case SidebarCommandType.OpenWorkspaceFile:
            if (command.payload?.path) pluginLog(sourceViewId, `opened workspace ${formatLogFilePath(baseDir, command.payload.path)}`);
            break;
        case SidebarCommandType.SaveWorkspaceFile:
            if (command.payload?.path) pluginLog(sourceViewId, `saved workspace ${formatLogFilePath(baseDir, command.payload.path)}`);
            break;
        default:
            break;
    }
}

export function formatWorkspaceCommandError(prefix: string, error: unknown): string {
    return `${prefix}: ${error instanceof Error ? error.message : String(error)}`;
}

export async function resolveWorkspaceBrowserRoot(
    baseDir: string,
    configuredBasePath?: string,
): Promise<string> {
    const baseWorkspaceRoot = path.resolve(baseDir || process.cwd());
    const configuredPath = configuredBasePath?.trim() || DEFAULT_WORKSPACE_BROWSER_PATH;
    const resolvedConfiguredPath = path.resolve(baseWorkspaceRoot, configuredPath);

    if (await fs.pathExists(resolvedConfiguredPath)) {
        return resolvedConfiguredPath;
    }

    const parentWorkspaceRoot = path.dirname(baseWorkspaceRoot);
    if (await fs.pathExists(parentWorkspaceRoot)) {
        return parentWorkspaceRoot;
    }

    if (await fs.pathExists(baseWorkspaceRoot)) {
        return baseWorkspaceRoot;
    }

    return process.cwd();
}

export interface CommandExecutionContext {
    sidebarHost: SidebarHost;
    boxManager: PaneBoxManager;
    sessionManager: PaneSessionManager;
    workspaceHandler: WorkspaceHandler;
    getConfig: () => Config | null;
    getBaseDir: () => string;
    setCwd: (cwd: string) => void;
    setLaunchCwd: (cwd: string) => void;
    writeFocusedPty: (data: string) => void;
    appendSystemMessage: (msg: string, isError?: boolean) => void;
    resetPaneRuntime: () => Promise<void>;
    applySidebarCommands: (commands: SidebarCommand[]) => Promise<void>;
}

export async function executeSidebarCommands(
    commands: SidebarCommand[],
    ctx: CommandExecutionContext,
): Promise<void> {
    for (const command of commands) {
        const sourceViewId = ctx.sidebarHost.getActiveViewId();
        logSidebarCommand(ctx.getBaseDir(), sourceViewId, command);
        switch (command.type) {
            case SidebarCommandType.ActivateView:
                if (typeof command.payload === 'string') {
                    const actCmds = ctx.sidebarHost.activateView(command.payload);
                    if (command.payload === COMMAND_PALETTE_PLUGIN_ID) {
                        (ctx.sidebarHost.getPlugin(COMMAND_PALETTE_PLUGIN_ID) as any)?.setReturnViewId?.(sourceViewId);
                    }
                    await ctx.sidebarHost.waitForView(command.payload);
                    await ctx.applySidebarCommands(actCmds);
                }
                break;
            case SidebarCommandType.OpenFile:
                if (command.payload?.path) {
                    ctx.sidebarHost.trackOpenFile(command.payload.path, command.payload.add_to_open_editors !== false);
                    ctx.sessionManager.openFileInTargetPane(command.payload.path, command.payload.focus !== false, command.payload.add_to_open_editors !== false);
                }
                break;
            case SidebarCommandType.OpenExternalFilePicker: await ctx.workspaceHandler.openExternalFilePicker(); break;
            case SidebarCommandType.OpenExternalFolderPicker: await ctx.workspaceHandler.openExternalFolderPicker(); break;
            case SidebarCommandType.RemoveExternal: await ctx.workspaceHandler.removeExternalEntry(); break;
            case SidebarCommandType.OpenWorkspacePicker: await ctx.workspaceHandler.openWorkspacePicker(); break;
            case SidebarCommandType.OpenWorkspaceFile: if (command.payload?.path) await ctx.workspaceHandler.openWorkspaceFile(String(command.payload.path)); break;
            case SidebarCommandType.SaveWorkspace: await ctx.workspaceHandler.saveWorkspace(); break;
            case SidebarCommandType.SaveWorkspaceFile: if (command.payload?.path) await ctx.workspaceHandler.saveWorkspaceFile(String(command.payload.path)); break;
            case SidebarCommandType.RunCommand:
                if (typeof command.payload === 'string') {
                    ctx.writeFocusedPty(`${command.payload}\r`);
                } else if (command.payload?.command) {
                    ctx.sessionManager.runCommandInTerminalPane(command.payload as RunCommandPayload);
                }
                break;
            case SidebarCommandType.SetStatus: if (command.payload) ctx.appendSystemMessage(String(command.payload)); break;
            case SidebarCommandType.SetError: if (command.payload) ctx.appendSystemMessage(String(command.payload), true); break;
            case SidebarCommandType.SetWorkspacePath:
                if (typeof command.payload === 'string') {
                    ctx.setCwd(command.payload);
                    ctx.setLaunchCwd(command.payload);
                    ctx.sidebarHost.setWorkspaceRoots([command.payload]);
                    await ctx.sidebarHost.waitForView(ctx.sidebarHost.getActiveViewId());
                }
                break;
            case SidebarCommandType.FocusTarget:
                if (typeof command.payload === 'number' || command.payload === SIDEBAR_NAV_FOCUS_TARGET || command.payload === SIDEBAR_FOCUS_TARGET) {
                    ctx.boxManager.focusTarget(command.payload as FocusTarget);
                }
                break;
            case SidebarCommandType.ResetLayout: await ctx.resetPaneRuntime(); break;
            case SidebarCommandType.SplitVertical: ctx.boxManager.splitFocusedPane(SplitDirection.Vertical); break;
            case SidebarCommandType.SplitHorizontal: ctx.boxManager.splitFocusedPane(SplitDirection.Horizontal); break;
            case SidebarCommandType.FocusNext: ctx.boxManager.focusNextPane(); break;
            case SidebarCommandType.FocusPrevious: ctx.boxManager.focusPreviousPane(); break;
            case SidebarCommandType.ClosePane: ctx.boxManager.closeFocusedPane(); break;
            case SidebarCommandType.NewTab: ctx.boxManager.addTabToFocusedPane(); break;
            case SidebarCommandType.ResizeWidthIncrease: ctx.boxManager.resizeFocusedPaneWidth(PANE_WIDTH_RESIZE_STEP, true); break;
            case SidebarCommandType.ResizeWidthDecrease: ctx.boxManager.resizeFocusedPaneWidth(-PANE_WIDTH_RESIZE_STEP, true); break;
            case SidebarCommandType.ResizeHeightIncrease: ctx.boxManager.resizeFocusedPaneHeight(PANE_HEIGHT_RESIZE_STEP, true); break;
            case SidebarCommandType.ResizeHeightDecrease: ctx.boxManager.resizeFocusedPaneHeight(-PANE_HEIGHT_RESIZE_STEP, true); break;
            case SidebarCommandType.ExecutePaletteItem: {
                const config = ctx.getConfig();
                if (typeof command.payload === 'number' && config) {
                    const palette = ctx.sidebarHost.getPlugin(COMMAND_PALETTE_PLUGIN_ID);
                    if (isPaletteExecutionPlugin(palette)) {
                        await ctx.applySidebarCommands(palette.executeByIndex(command.payload, config));
                    }
                }
                break;
            }
            default: break;
        }
    }
}
