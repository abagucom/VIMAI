import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import type { BuiltinPluginContext, BuiltinPluginModule, SidebarPlugin } from '../plugins-tool-read/plugins.ts';

const BUILTIN_PLUGIN_DIRECTORY = 'plugins';
const DEFAULT_PLUGIN_ORDER = 1000;
const MODULE_DIR = path.dirname(fileURLToPath(import.meta.url));

const requireModule = createRequire(import.meta.url);

interface BuiltinPluginDefinition {
    pluginId: string;
    pluginOrder: number;
    entryPath: string;
    createBuiltinPlugin(context: BuiltinPluginContext): SidebarPlugin;
}

export interface BuiltinPluginDiscoveryResult {
    definitions: BuiltinPluginDefinition[];
    errors: string[];
}

export interface BuiltinPluginLoadResult {
    plugins: SidebarPlugin[];
    errors: string[];
}

function formatError(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
}

function isBuiltinPluginEntry(fileName: string): boolean {
    return fileName.endsWith('.plugin.js') || fileName.endsWith('.plugin.ts');
}

function toRuntimeModulePath(entryPath: string): string {
    return entryPath.endsWith('.ts')
        ? `${entryPath.slice(0, -3)}.js`
        : entryPath;
}

function compareDefinitions(left: BuiltinPluginDefinition, right: BuiltinPluginDefinition): number {
    return left.pluginOrder - right.pluginOrder
        || left.pluginId.localeCompare(right.pluginId)
        || left.entryPath.localeCompare(right.entryPath);
}

export class BuiltinPluginLoader {
    static defaultPluginRoot(): string {
        return path.resolve(MODULE_DIR, '..', '..', BUILTIN_PLUGIN_DIRECTORY);
    }

    static async discoverDefinitions(pluginRoot: string = this.defaultPluginRoot(), externalPaths: string[] = []): Promise<BuiltinPluginDiscoveryResult> {
        const definitions: BuiltinPluginDefinition[] = [];
        const errors: string[] = [];
        const processFiles = async (files: string[], basePath: string) => {
            for (const entryPath of files) {
                const runtimeModulePath = toRuntimeModulePath(entryPath);

                try {
                    let moduleExports: Partial<BuiltinPluginModule>;
                    try {
                        moduleExports = requireModule(runtimeModulePath);
                    } catch {
                        moduleExports = await import('file://' + runtimeModulePath);
                    }

                    if (typeof moduleExports.pluginId !== 'string' || !moduleExports.pluginId.trim()) {
                        errors.push(`Invalid builtin plugin id in ${path.relative(basePath, entryPath)}`);
                        continue;
                    }

                    if (typeof moduleExports.createBuiltinPlugin !== 'function') {
                        errors.push(`Missing createBuiltinPlugin export in ${path.relative(basePath, entryPath)}`);
                        continue;
                    }

                    definitions.push({
                        pluginId: moduleExports.pluginId,
                        pluginOrder: typeof moduleExports.pluginOrder === 'number' ? moduleExports.pluginOrder : DEFAULT_PLUGIN_ORDER,
                        entryPath,
                        createBuiltinPlugin: moduleExports.createBuiltinPlugin,
                    });
                } catch (error) {
                    errors.push(`Unable to load ${path.relative(basePath, entryPath)}: ${formatError(error)}`);
                }
            }
        };
        if (fs.existsSync(pluginRoot)) {
            const findPluginEntries = (dir: string): string[] => {
                const entries: string[] = [];
                for (const item of fs.readdirSync(dir, { withFileTypes: true })) {
                    const itemPath = path.join(dir, item.name);
                    if (item.isDirectory()) {
                        entries.push(...findPluginEntries(itemPath));
                    } else if (item.isFile() && isBuiltinPluginEntry(item.name)) {
                        entries.push(itemPath);
                    }
                }
                return entries;
            };

            for (const directoryEntry of fs.readdirSync(pluginRoot, { withFileTypes: true })) {
                if (!directoryEntry.isDirectory()) {
                    continue;
                }
                const pluginDirectory = path.join(pluginRoot, directoryEntry.name);
                const entryFiles = findPluginEntries(pluginDirectory).sort();
                await processFiles(entryFiles, pluginRoot);
            }
        }

        if (externalPaths.length > 0) {
            const externalEntries = externalPaths.filter(isBuiltinPluginEntry);
            await processFiles(externalEntries, process.cwd());
        }

        definitions.sort(compareDefinitions);
        return { definitions, errors };
    }

    static async discoverPluginIds(pluginRoot: string = this.defaultPluginRoot(), externalPaths: string[] = []): Promise<string[]> {
        const result = await this.discoverDefinitions(pluginRoot, externalPaths);
        return result.definitions.map(definition => definition.pluginId);
    }

    static async loadPlugins(context: BuiltinPluginContext, pluginRoot: string = this.defaultPluginRoot(), externalPaths: string[] = []): Promise<BuiltinPluginLoadResult> {
        const { definitions, errors } = await this.discoverDefinitions(pluginRoot, externalPaths);
        const plugins: SidebarPlugin[] = [];

        for (const definition of definitions) {
            try {
                plugins.push(definition.createBuiltinPlugin(context));
            } catch (error) {
                errors.push(`Unable to create builtin plugin ${definition.pluginId}: ${formatError(error)}`);
            }
        }

        return { plugins, errors };
    }
}
