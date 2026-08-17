#!/usr/bin/env node
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { VimaiApp } from './app/core/entry/app.ts';
import { time, printTimings, resetTimings } from './core/timings.js';
import { runMigrations, showDeprecationWarnings } from './migrations.js';

function isMainModule(): boolean {
    const entryPath = process.argv[1];
    return !!entryPath && resolve(entryPath) === fileURLToPath(import.meta.url);
}

// -----------------------------------------------------------------------------
// VIMAI SDK Exports
// -----------------------------------------------------------------------------
export { VimaiApp } from './app/core/entry/app.ts';
export { RpcServer } from './modes/rpc/rpc.server.ts';
export { PtyManager } from './core/pty.manager.js';
export { NeovimService } from './core/neovim.service.js';
export { ConfigManager } from './core/config.js';
export type { Config } from './core/config.js';
export { BuiltinPluginLoader } from './core/builtin-plugin-loader.js';
export type { BuiltinPluginContext } from './core/plugins.js';
export type { PackageManager } from './core/package-manager.js';
export * from './core/sdk/sdk.js';
export * from './modes/index.js';
export { APP_NAME, CONFIG_DIR_NAME, VERSION, getAgentDir } from './config.js';

// -----------------------------------------------------------------------------
// CLI Entry Point
// -----------------------------------------------------------------------------
export async function runCli(): Promise<void> {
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
