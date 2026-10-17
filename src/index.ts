#!/usr/bin/env node
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { VimaiApp } from './app/app-entry/app.ts';
import { time, printTimings, resetTimings } from './system-shortcuts/timings.js';
import { runMigrations, showDeprecationWarnings } from './app/app-types/migrations.js';

function isMainModule(): boolean {
    const entryPath = process.argv[1];
    return !!entryPath && resolve(entryPath) === fileURLToPath(import.meta.url);
}

// -----------------------------------------------------------------------------
// VIMAI SDK Exports
// -----------------------------------------------------------------------------
export { VimaiApp } from './app/app-entry/app.ts';
export { RpcServer } from './modes/rpc/rpc.server.ts';
export { PtyManager } from './session-pty/pty.manager.js';
export { NeovimService, VimService } from './session-jobs/neovim.service.js';
export { ConfigManager } from './app/app-entry/config.js';
export type { Config } from './app/app-entry/config.js';
export { BuiltinPluginLoader } from './plugins-loader/builtin-plugin-loader.js';
export type { BuiltinPluginContext } from './plugins-tool-read/plugins.js';
export type { PackageManager } from './plugins-manager/package-manager.js';
export { createAgentSession } from './system-sdk/sdk.js';
export * from "./plugins-tool-view/index.js";
export { APP_NAME, CONFIG_DIR_NAME, VERSION, getAgentDir } from './app/app-entry/config.js';

// -----------------------------------------------------------------------------
// CLI Entry Point
// -----------------------------------------------------------------------------
export async function runCli(): Promise<void> {
    try {
        spawnSync('git', ['config', '--global', 'diff.tool', 'vimdiff'], { stdio: 'ignore' });
    } catch {
        // Ignore if git is unavailable
    }
    resetTimings();
    await time('start', async () => {});

    const { deprecationWarnings } = runMigrations(process.cwd());
    if (deprecationWarnings.length > 0) {
        await showDeprecationWarnings(deprecationWarnings);
    }

    await time('initApp', async () => {});
    const app = new VimaiApp(process.cwd());
    app.run();
    await time('appStarted', async () => {});
    printTimings();
}

if (isMainModule()) {
    void runCli().catch((error: unknown) => {
        const message = error instanceof Error ? (error.stack ?? error.message) : String(error);
        process.stderr.write(`${message}\n`);
        process.exitCode = 1;
    });
}
