import fs from 'fs-extra';
import path from 'path';
import { z } from 'zod';
import { LayoutNode } from '../system-layout/layout.ts';
import { PersistedState, StateManager } from '../system-telemetry/state.ts';

const DEFAULT_WORKSPACE_SHORTCUT_NAME = 'workspace';
const WORKSPACE_SHORTCUT_VERSION = 1;
const WORKSPACE_ROOT_INDEX = 0;

export const WORKSPACE_SHORTCUT_EXTENSION = '.workspace';

const WorkspaceShortcutDocumentSchema = z.object({
    folders: z.array(z.object({ path: z.string() })).min(1),
    settings: z.record(z.string(), z.unknown()).optional().default({}),
    vimai: z.object({
        version: z.number().int().positive().optional().default(WORKSPACE_SHORTCUT_VERSION),
        state: z.unknown().optional(),
    }).optional(),
});

export interface LoadedWorkspaceShortcut {
    filePath: string;
    workspaceRoot: string;
    state: PersistedState;
}

type PersistedStateRecord = Record<string, unknown>;

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function normalizePaneCommands(value: unknown): Record<number, string> {
    if (!isRecord(value)) {
        return {};
    }

    return Object.entries(value).reduce<Record<number, string>>((commands, [paneId, command]) => {
        const numericPaneId = Number.parseInt(paneId, 10);
        if (!Number.isFinite(numericPaneId) || typeof command !== 'string') {
            return commands;
        }

        commands[numericPaneId] = command;
        return commands;
    }, {});
}

function normalizeSidebarPluginState(value: unknown): Record<string, unknown> {
    return isRecord(value) ? value : {};
}

function normalizeLayout(value: unknown): LayoutNode | null {
    if (value === null) {
        return null;
    }

    return isRecord(value) ? value as LayoutNode : null;
}

function normalizePersistedState(value: unknown): PersistedState {
    const defaultState = StateManager.defaultState();
    if (!isRecord(value)) {
        return defaultState;
    }

    const record = value as PersistedStateRecord;
    return {
        next_pane_id: typeof record.next_pane_id === 'number' ? record.next_pane_id : defaultState.next_pane_id,
        focused: typeof record.focused === 'number' ? record.focused : defaultState.focused,
        layout: normalizeLayout(record.layout),
        pane_commands: normalizePaneCommands(record.pane_commands),
        sidebar_active_view: typeof record.sidebar_active_view === 'string'
            ? record.sidebar_active_view
            : defaultState.sidebar_active_view,
        sidebar_plugin_state: normalizeSidebarPluginState(record.sidebar_plugin_state),
    };
}

export class WorkspaceShortcutManager {
    static ensureExtension(fileName: string): string {
        const trimmed = fileName.trim();
        if (!trimmed) {
            throw new Error('Workspace file path cannot be empty.');
        }

        return trimmed.endsWith(WORKSPACE_SHORTCUT_EXTENSION)
            ? trimmed
            : `${trimmed}${WORKSPACE_SHORTCUT_EXTENSION}`;
    }

    static normalizeFilePath(filePath: string): string {
        return path.resolve(this.ensureExtension(filePath));
    }

    static defaultFileName(workspaceRoot: string, existingFilePath: string | null = null): string {
        const explicitName = existingFilePath ? path.basename(existingFilePath) : '';
        const rootName = path.basename(path.resolve(workspaceRoot));
        const baseName = explicitName || rootName || DEFAULT_WORKSPACE_SHORTCUT_NAME;
        return this.ensureExtension(baseName);
    }

    static async save(filePath: string, workspaceRoot: string, state: PersistedState): Promise<string> {
        const normalizedFilePath = this.normalizeFilePath(filePath);
        const normalizedWorkspaceRoot = path.resolve(workspaceRoot);
        const relativeWorkspacePath = path.relative(path.dirname(normalizedFilePath), normalizedWorkspaceRoot) || '.';

        await fs.ensureDir(path.dirname(normalizedFilePath));
        await fs.writeJson(normalizedFilePath, {
            folders: [{ path: relativeWorkspacePath }],
            settings: {},
            vimai: {
                version: WORKSPACE_SHORTCUT_VERSION,
                state,
            },
        }, { spaces: 2 });

        return normalizedFilePath;
    }

    static async load(filePath: string): Promise<LoadedWorkspaceShortcut> {
        const normalizedFilePath = this.normalizeFilePath(filePath);
        if (!await fs.pathExists(normalizedFilePath)) {
            throw new Error(`Workspace file not found: ${normalizedFilePath}`);
        }

        const document = WorkspaceShortcutDocumentSchema.parse(await fs.readJson(normalizedFilePath));
        const folderPath = document.folders[WORKSPACE_ROOT_INDEX]?.path?.trim();
        if (!folderPath) {
            throw new Error(`Workspace file is missing a folder path: ${normalizedFilePath}`);
        }

        const workspaceRoot = path.resolve(path.dirname(normalizedFilePath), folderPath);
        if (!await fs.pathExists(workspaceRoot)) {
            throw new Error(`Workspace root not found: ${workspaceRoot}`);
        }

        return {
            filePath: normalizedFilePath,
            workspaceRoot,
            state: normalizePersistedState(document.vimai?.state),
        };
    }
}