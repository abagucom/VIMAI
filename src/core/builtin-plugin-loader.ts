import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { BuiltinPluginContext, BuiltinPluginModule, SidebarPlugin } from './plugins.js';

const BUILTIN_PLUGIN_DIRECTORY = 'plugins';
const DEFAULT_PLUGIN_ORDER = 1000;

const requireModule = createRequire(__filename);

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
        return path.resolve(__dirname, '..', '..', BUILTIN_PLUGIN_DIRECTORY);
    }

    static discoverDefinitions(pluginRoot: string = this.defaultPluginRoot()): BuiltinPluginDiscoveryResult {
        if (!fs.existsSync(pluginRoot)) {
            return { definitions: [], errors: [] };
        }

        const definitions: BuiltinPluginDefinition[] = [];
        const errors: string[] = [];

        for (const directoryEntry of fs.readdirSync(pluginRoot, { withFileTypes: true })) {
            if (!directoryEntry.isDirectory()) {
                continue;
            }

            const pluginDirectory = path.join(pluginRoot, directoryEntry.name);
            const entryFiles = fs.readdirSync(pluginDirectory)
                .filter(isBuiltinPluginEntry)
                .sort();

            for (const entryFile of entryFiles) {
                const entryPath = path.join(pluginDirectory, entryFile);
                const runtimeModulePath = toRuntimeModulePath(entryPath);

                try {
                    const moduleExports = requireModule(runtimeModulePath) as Partial<BuiltinPluginModule>;

                    if (typeof moduleExports.pluginId !== 'string' || !moduleExports.pluginId.trim()) {
                        errors.push(`Invalid builtin plugin id in ${path.relative(pluginRoot, entryPath)}`);
                        continue;
                    }

                    if (typeof moduleExports.createBuiltinPlugin !== 'function') {
                        errors.push(`Missing createBuiltinPlugin export in ${path.relative(pluginRoot, entryPath)}`);
                        continue;
                    }

                    definitions.push({
                        pluginId: moduleExports.pluginId,
                        pluginOrder: typeof moduleExports.pluginOrder === 'number' ? moduleExports.pluginOrder : DEFAULT_PLUGIN_ORDER,
                        entryPath,
                        createBuiltinPlugin: moduleExports.createBuiltinPlugin,
                    });
                } catch (error) {
                    errors.push(`Unable to load ${path.relative(pluginRoot, entryPath)}: ${formatError(error)}`);
                }
            }
        }

        definitions.sort(compareDefinitions);
        return { definitions, errors };
    }

    static discoverPluginIds(pluginRoot: string = this.defaultPluginRoot()): string[] {
        return this.discoverDefinitions(pluginRoot).definitions.map(definition => definition.pluginId);
    }

    static loadPlugins(context: BuiltinPluginContext, pluginRoot: string = this.defaultPluginRoot()): BuiltinPluginLoadResult {
        const { definitions, errors } = this.discoverDefinitions(pluginRoot);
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