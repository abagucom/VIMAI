#!/usr/bin/env node
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { VimaiApp } from './app/app.js';
import { RpcServer } from './rpc/rpc.server.js';
import { time, printTimings, resetTimings } from './core/timings.js';
import { runMigrations, showDeprecationWarnings } from './migrations.js';
import type { MainOptions } from './main.js';

const AGENT_FLAG = '--agent';
const AGENT_PACKAGE_COMMANDS = new Set(['install', 'remove', 'update', 'list', 'uninstall', 'config']);
const AGENT_TRIGGER_FLAGS = new Set([
    AGENT_FLAG,
    '--help',
    '-h',
    '--version',
    '--print',
    '--list-models',
    '--model',
    '--provider',
    '--session',
    '--resume',
    '--continue',
    '--fork',
    '--export',
    '--api-key',
    '--thinking',
    '--tools',
    '--no-tools',
    '--no-builtin-tools',
    '--offline',
]);

async function loadAgentMain() {
    const { main } = await import('./main.js');
    return main;
}

function getMode(args: string[]): string | undefined {
    const modeIndex = args.indexOf('--mode');
    return modeIndex !== -1 && args.length > modeIndex + 1 ? args[modeIndex + 1] : undefined;
}

function shouldRunAgentCli(args: string[]): boolean {
    if (args.length === 0) {
        return false;
    }

    const mode = getMode(args);
    if (mode === 'editor') {
        return false;
    }
    if (mode) {
        return true;
    }

    if (AGENT_PACKAGE_COMMANDS.has(args[0] ?? '')) {
        return true;
    }

    return args.some((arg) => AGENT_TRIGGER_FLAGS.has(arg));
}

function normalizeAgentArgs(args: string[]): string[] {
    return args.filter((arg) => arg !== AGENT_FLAG);
}

function isMainModule(): boolean {
    const entryPath = process.argv[1];
    return !!entryPath && resolve(entryPath) === fileURLToPath(import.meta.url);
}

// -----------------------------------------------------------------------------
// VIMAI SDK Exports
// -----------------------------------------------------------------------------
export { VimaiApp } from './app/app.js';
export { RpcServer } from './rpc/rpc.server.js';
export { PtyManager } from './core/pty.manager.js';
export { NeovimService } from './core/neovim.service.js';
export { ConfigManager } from './core/config.js';
export type { Config } from './core/config.js';
export { BuiltinPluginLoader } from './core/builtin-plugin-loader.js';
export type { BuiltinPluginContext } from './core/plugins.js';
export type { PackageManager } from './core/package-manager.js';
export * from './core/sdk.js';
export * from './modes/index.js';
export { APP_NAME, CONFIG_DIR_NAME, VERSION, getAgentDir } from './config.js';

export async function agentMain(args: string[], options?: MainOptions) {
    const runAgentMain = await loadAgentMain();
    return runAgentMain(args, options);
}

// -----------------------------------------------------------------------------
// CLI Entry Point
// -----------------------------------------------------------------------------
export async function runCli(args: string[] = process.argv.slice(2)): Promise<void> {
    if (shouldRunAgentCli(args)) {
        const runAgentMain = await loadAgentMain();
        await runAgentMain(normalizeAgentArgs(args));
        return;
    }

    resetTimings();
    time('start');

    const { deprecationWarnings } = runMigrations(process.cwd());
    if (deprecationWarnings.length > 0) {
        await showDeprecationWarnings(deprecationWarnings);
    }

    time('initApp');
    const app = new VimaiApp(process.cwd());
    app.run();
    time('appStarted');
    printTimings();
}

if (isMainModule()) {
    void runCli().catch((error: unknown) => {
        const message = error instanceof Error ? (error.stack ?? error.message) : String(error);
        process.stderr.write(`${message}\n`);
        process.exitCode = 1;
    });
}
