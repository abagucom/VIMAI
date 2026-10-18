#!/usr/bin/env node
import { resolve, join } from 'node:path';
import { existsSync, readFileSync, writeFileSync, unlinkSync, mkdirSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { VimaiApp } from './app/app-entry/app.ts';
import { time, printTimings, resetTimings } from './system-shortcuts/timings.js';
import { runMigrations, showDeprecationWarnings } from './app/app-types/migrations.js';

function isMainModule(): boolean {
    const entryPath = process.argv[1];
    return !!entryPath && resolve(entryPath) === fileURLToPath(import.meta.url);
}

function killExistingVimaiInstances(): void {
    if (process.env.NODE_ENV === 'test' || process.env.VITEST) {
        return;
    }

    const pidFile = join(process.cwd(), 'temp', 'vimai.pid');
    if (existsSync(pidFile)) {
        const oldPid = parseInt(readFileSync(pidFile, 'utf8').trim(), 10);
        if (oldPid && oldPid !== process.pid && existsSync(`/proc/${oldPid}`)) {
            process.kill(oldPid, 'SIGKILL');
        }
    }

    if (existsSync('/proc')) {
        const entries = readdirSync('/proc');
        for (const entry of entries) {
            if (!/^\d+$/.test(entry)) continue;
            const pid = Number(entry);
            if (pid === process.pid || pid === process.ppid) continue;
            const cmdPath = `/proc/${pid}/cmdline`;
            if (existsSync(cmdPath)) {
                const cmdline = readFileSync(cmdPath, 'utf8');
                if (cmdline.includes('src/index.ts') && !cmdline.includes('dev-run')) {
                    if (existsSync(`/proc/${pid}`)) {
                        process.kill(pid, 'SIGKILL');
                    }
                }
            }
        }
    }

    mkdirSync(join(process.cwd(), 'temp'), { recursive: true });
    writeFileSync(pidFile, String(process.pid));
}

function removePidFile(): void {
    if (process.env.NODE_ENV === 'test' || process.env.VITEST) {
        return;
    }

    const pidFile = join(process.cwd(), 'temp', 'vimai.pid');
    if (existsSync(pidFile)) {
        unlinkSync(pidFile);
    }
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
    killExistingVimaiInstances();

    {
        spawnSync('git', ['config', '--global', 'diff.tool', 'vimdiff'], { stdio: 'ignore' });
    }
    resetTimings();
    await time('start', async () => {});

    const { deprecationWarnings } = runMigrations(process.cwd());
    if (deprecationWarnings.length > 0) {
        await showDeprecationWarnings(deprecationWarnings);
    }

    await time('initApp', async () => {});
    const app = new VimaiApp(process.cwd());

    let cleanedUp = false;
    const cleanup = () => {
        if (cleanedUp) return;
        cleanedUp = true;
        removePidFile();
        {
            app.destroy();
        }
        process.exit(0);
    };

    process.once('SIGTERM', cleanup);
    process.once('SIGINT', cleanup);
    process.once('SIGQUIT', cleanup);
    process.once('SIGHUP', cleanup);
    process.once('SIGUSR2', cleanup);
    process.once('exit', removePidFile);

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
