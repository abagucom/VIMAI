import fs from "fs-extra";
import path from "path";
import type { Config } from "../app/app-entry/config.js";
import type { Rect } from "../system-layout/layout.js";
import type { Skill, PromptTemplate } from "../plugins-tool-view/index.js";

const TEMP_DIRECTORY = "temp";
const LOG_FILE_EXTENSION = ".log";

export interface SidebarWorkerStatsSnapshot {
	id: string;
	label: string;
	totalRequests: number;
	activeRequests: number;
	failedRequests: number;
	totalDurationMs: number;
	maxDurationMs: number;
	minDurationMs: number;
	avgDurationMs: number;
	lastDurationMs: number;
	busy: boolean;
	queueDepth: number;
	peakQueueDepth: number;
	requestsHandled: number;
	totalBusyTimeMs: number;
	maxRequestTimeMs: number;
	lastRequest: string;
	lastRequestTimeMs: number;
}

const SIDEBAR_WORKER_REGISTRY = new Map<string, SidebarWorkerStatsSnapshot>();

export function createSidebarWorkerStats(label: string): SidebarWorkerStatsSnapshot {
	return {
		id: label,
		label,
		totalRequests: 0,
		activeRequests: 0,
		failedRequests: 0,
		totalDurationMs: 0,
		maxDurationMs: 0,
		minDurationMs: 0,
		avgDurationMs: 0,
		lastDurationMs: 0,
		busy: false,
		queueDepth: 0,
		peakQueueDepth: 0,
		requestsHandled: 0,
		totalBusyTimeMs: 0,
		maxRequestTimeMs: 0,
		lastRequest: "idle",
		lastRequestTimeMs: 0,
	};
}

export function ensureSidebarWorkerStats(id: string, label: string): SidebarWorkerStatsSnapshot {
	const existing = SIDEBAR_WORKER_REGISTRY.get(id);
	if (existing) {
		if (label) existing.label = label;
		return existing;
	}
	const created = createSidebarWorkerStats(label);
	created.id = id;
	SIDEBAR_WORKER_REGISTRY.set(id, created);
	return created;
}

export function beginSidebarRequest(id: string, label: string): number {
	const stats = ensureSidebarWorkerStats(id, label);
	stats.queueDepth += 1;
	stats.peakQueueDepth = Math.max(stats.peakQueueDepth, stats.queueDepth);
	stats.busy = true;
	stats.lastRequest = label;
	return Date.now();
}

export function endSidebarRequest(id: string, startedAt: number): void {
	const stats = SIDEBAR_WORKER_REGISTRY.get(id);
	if (!stats) return;
	const elapsed = Math.max(0, Date.now() - startedAt);
	stats.queueDepth = Math.max(0, stats.queueDepth - 1);
	stats.busy = stats.queueDepth > 0;
	stats.requestsHandled += 1;
	stats.totalBusyTimeMs += elapsed;
	stats.maxRequestTimeMs = Math.max(stats.maxRequestTimeMs, elapsed);
	stats.lastRequestTimeMs = elapsed;
}

export function recordSidebarRequest<T>(id: string, label: string, callback: () => T): T {
	const startedAt = beginSidebarRequest(id, label);
	const result = callback();
	endSidebarRequest(id, startedAt);
	return result;
}

export async function recordSidebarRequestAsync<T>(id: string, label: string, callback: () => Promise<T>): Promise<T> {
	const startedAt = beginSidebarRequest(id, label);
	const result = await callback();
	endSidebarRequest(id, startedAt);
	return result;
}

export function getSidebarWorkerStats(id: string): SidebarWorkerStatsSnapshot | undefined {
	const stats = SIDEBAR_WORKER_REGISTRY.get(id);
	return stats ? { ...stats } : undefined;
}

export function clearSidebarWorkerStatsForTest(): void {
	SIDEBAR_WORKER_REGISTRY.clear();
}

export function pluginLogPath(id: string): string {
	return path.join(process.cwd(), TEMP_DIRECTORY, `${id}${LOG_FILE_EXTENSION}`);
}

let logDirEnsured = false;
const logBuffers = new Map<string, string[]>();
let flushScheduled = false;

function ensureLogDirectory(): void {
	if (!logDirEnsured) {
		const logDirectory = path.join(process.cwd(), TEMP_DIRECTORY);
		if (!fs.existsSync(logDirectory)) {
			fs.mkdirSync(logDirectory, { recursive: true });
		}
		logDirEnsured = true;
	}
}

function flushLogBuffers(): void {
	flushScheduled = false;
	ensureLogDirectory();
	for (const [logPath, lines] of logBuffers.entries()) {
		if (lines.length === 0) continue;
		const chunk = lines.join('');
		lines.length = 0;
		fs.appendFile(logPath, chunk, 'utf8', () => {});
	}
}

export function clearPluginLog(id: string): void {
	const logPath = pluginLogPath(id);
	const queue = logBuffers.get(logPath);
	if (queue) queue.length = 0;
	if (fs.existsSync(logPath)) {
		fs.removeSync(logPath);
	}
}

export function formatLogPath(basePath: string, targetPath: string): string {
	const relativePath = path.relative(basePath, targetPath);
	if (!relativePath) return path.basename(targetPath) || targetPath;
	if (!relativePath.startsWith("..") && !path.isAbsolute(relativePath)) return relativePath;
	return targetPath;
}

export function pluginLog(id: string, message: string): void {
	const logPath = pluginLogPath(id);
	const line = `${new Date().toISOString()} ${message}\n`;
	ensureLogDirectory();

	if (process.env.NODE_ENV === 'test' || Boolean(process.env.VITEST)) {
		fs.appendFileSync(logPath, line);
		return;
	}

	let queue = logBuffers.get(logPath);
	if (!queue) {
		queue = [];
		logBuffers.set(logPath, queue);
	}
	queue.push(line);

	if (!flushScheduled) {
		flushScheduled = true;
		setImmediate(flushLogBuffers);
	}
}

export enum SidebarCommandType {
	ActivateView = "ActivateView",
	OpenFile = "OpenFile",
	OpenExternalFilePicker = "OpenExternalFilePicker",
	OpenExternalFolderPicker = "OpenExternalFolderPicker",
	RemoveExternal = "RemoveExternal",
	OpenWorkspacePicker = "OpenWorkspacePicker",
	OpenWorkspaceFile = "OpenWorkspaceFile",
	RunCommand = "RunCommand",
	SetStatus = "SetStatus",
	ClearStatus = "ClearStatus",
	SetError = "SetError",
	ClearError = "ClearError",
	FocusTarget = "FocusTarget",
	SetWorkspacePath = "SetWorkspacePath",
	SaveWorkspace = "SaveWorkspace",
	SaveWorkspaceFile = "SaveWorkspaceFile",
	ResetLayout = "ResetLayout",
	SplitVertical = "SplitVertical",
	SplitHorizontal = "SplitHorizontal",
	FocusNext = "FocusNext",
	FocusPrevious = "FocusPrevious",
	ClosePane = "ClosePane",
	NewTab = "NewTab",
	ExecutePaletteItem = "ExecutePaletteItem",
	ResizeWidthIncrease = "ResizeWidthIncrease",
	ResizeWidthDecrease = "ResizeWidthDecrease",
	ResizeHeightIncrease = "ResizeHeightIncrease",
	ResizeHeightDecrease = "ResizeHeightDecrease",
}

export const PALETTE_COMMAND_TYPES = new Set<SidebarCommandType>([
	SidebarCommandType.SaveWorkspace,
	SidebarCommandType.ResetLayout,
	SidebarCommandType.SplitVertical,
	SidebarCommandType.SplitHorizontal,
	SidebarCommandType.FocusNext,
	SidebarCommandType.FocusPrevious,
	SidebarCommandType.ClosePane,
	SidebarCommandType.NewTab,
	SidebarCommandType.ResizeWidthIncrease,
	SidebarCommandType.ResizeWidthDecrease,
	SidebarCommandType.ResizeHeightIncrease,
	SidebarCommandType.ResizeHeightDecrease,
]);

export interface SidebarCommand {
	type: SidebarCommandType;
	payload?: any;
}

export interface RunCommandPayload {
	command: string;
	cwd?: string;
	focus?: boolean;
	paneId?: number;
}

export interface BuiltinPluginContext {
	workspaceRoot: string;
	config: Config;
	skills: Skill[];
	promptTemplates: PromptTemplate[];
	requestRender: () => void;
}

export interface BuiltinPluginModule {
	pluginId: string;
	pluginOrder?: number;
	createBuiltinPlugin(context: BuiltinPluginContext): SidebarPlugin;
}

export interface SidebarPlugin {
	id: string;
	label: string;
	commandLabel(): string;
	renderLines(innerWidth: number, viewportHeight?: number): string[];
	selectedIndex?(): number | null;
	waitUntilReady?(): Promise<void>;
	handleKey(ch: string, key: any, config: Config): SidebarCommand[] | Promise<SidebarCommand[]>;
	handleClick(area: Rect, col: number, row: number): SidebarCommand[];
	handleSelect?(index: number): SidebarCommand[] | Promise<SidebarCommand[]>;
	executeByIndex?(index: number, config: Config): SidebarCommand[];
	handleMouseDown?(area: Rect, col: number, row: number): SidebarCommand[];
	handleMouseDrag?(area: Rect, col: number, row: number): SidebarCommand[];
	handleMouseUp?(area: Rect, col: number, row: number): SidebarCommand[];
	handleWheelUp?(area: Rect, col: number, row: number): SidebarCommand[];
	handleWheelDown?(area: Rect, col: number, row: number): SidebarCommand[];
	restoreState(cwd: string, state: any): void;
	persistState(): any;
	onActivated?(): SidebarCommand[];
	onOpenFilesChanged?(files: string[]): void;
	onRootsChanged?(roots: string[]): void;
	onViewOrderChanged?(viewIds: string[]): void;
}

export interface PaletteExecutionPlugin extends SidebarPlugin {
	executeByIndex(index: number, config: Config): SidebarCommand[];
}

export interface WorkspaceShortcutPickerPlugin extends SidebarPlugin {
	beginWorkspaceShortcutSave(browserRoot: string, defaultFileName: string): Promise<void> | void;
	beginWorkspaceShortcutOpen(browserRoot: string): Promise<void> | void;
	beginExternalFilePicker?(browserRoot: string): Promise<void> | void;
	beginExternalFolderPicker?(browserRoot: string): Promise<void> | void;
	removeSelectedExternalEntry?(): Promise<SidebarCommand[]> | SidebarCommand[];
	completeWorkspaceShortcutSave?(savedPath: string): Promise<void> | void;
	failWorkspaceShortcutSave?(message: string): Promise<void> | void;
}

export function isPaletteExecutionPlugin(plugin: SidebarPlugin | null): plugin is PaletteExecutionPlugin {
	return Boolean(plugin && typeof (plugin as PaletteExecutionPlugin).executeByIndex === "function");
}

export function isWorkspaceShortcutPickerPlugin(plugin: SidebarPlugin | null): plugin is WorkspaceShortcutPickerPlugin {
	return Boolean(
		plugin &&
		typeof (plugin as WorkspaceShortcutPickerPlugin).beginWorkspaceShortcutSave === "function" &&
		typeof (plugin as WorkspaceShortcutPickerPlugin).beginWorkspaceShortcutOpen === "function"
	);
}
