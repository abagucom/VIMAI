
export type BashSpawnContext = any;
export type BashSpawnHook = any;
export type BashToolDetails = any;
export type BashToolInput = any;
export type BashToolOptions = any;
export const createBashTool: any = null;
export const createBashToolDefinition: any = null;

export const withFileMutationQueue: any = null;
export const createEditTool: any = null;
export const createEditToolDefinition: any = null;
export type EditToolOptions = any;

export const createFindTool: any = null;
export const createFindToolDefinition: any = null;
export type FindToolOptions = any;

export const createGrepTool: any = null;
export const createGrepToolDefinition: any = null;
export type GrepToolOptions = any;

export const createLsTool: any = null;
export const createLsToolDefinition: any = null;
export type LsToolOptions = any;

export const createReadTool: any = null;
export const createReadToolDefinition: any = null;
export type ReadToolOptions = any;

export const createWriteTool: any = null;
export const createWriteToolDefinition: any = null;
export type WriteToolOptions = any;

export type Tool = any;
export type ToolDef = any;
export type ToolName = "read" | "bash" | "edit" | "write" | "grep" | "find" | "ls";
export const allToolNames: Set<ToolName> = new Set(["read", "bash", "edit", "write", "grep", "find", "ls"]);

export interface ToolsOptions {
    read?: ReadToolOptions;
    bash?: BashToolOptions;
    write?: WriteToolOptions;
    edit?: EditToolOptions;
    grep?: GrepToolOptions;
    find?: FindToolOptions;
    ls?: LsToolOptions;
}

export function createToolDefinition(toolName: ToolName, cwd: string, options?: ToolsOptions): ToolDef { return {} as any; }
export function createTool(toolName: ToolName, cwd: string, options?: ToolsOptions): Tool { return {} as any; }
export function createCodingToolDefinitions(cwd: string, options?: ToolsOptions): ToolDef[] { return []; }
export function createReadOnlyToolDefinitions(cwd: string, options?: ToolsOptions): ToolDef[] { return []; }
export function createAllToolDefinitions(cwd: string, options?: ToolsOptions): Record<ToolName, ToolDef> { return {} as any; }
export function createCodingTools(cwd: string, options?: ToolsOptions): Tool[] { return []; }
export function createReadOnlyTools(cwd: string, options?: ToolsOptions): Tool[] { return []; }
export function createAllTools(cwd: string, options?: ToolsOptions): Record<ToolName, Tool> { return {} as any; }
    