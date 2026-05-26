#!/usr/bin/env node
import { VimaiApp } from './app/app.js';
import { RpcServer } from './rpc/rpc.server.js';
import { parseArgs } from 'util';
import { time, printTimings, resetTimings } from './core/timings.js';
import { runMigrations, showDeprecationWarnings } from './migrations.js';

// -----------------------------------------------------------------------------
// VIMAI SDK Exports
// -----------------------------------------------------------------------------
export { VimaiApp } from './app/app.js';
export { RpcServer } from './rpc/rpc.server.js';
export { PtyManager } from './core/pty.manager.js';
export { NeovimService } from './core/neovim.service.js';
export { ConfigManager, Config } from './core/config.js';
export { BuiltinPluginLoader } from './core/builtin-plugin-loader.js';
export { BuiltinPluginContext } from './core/plugins.js';
export { PackageManager } from './core/package-manager.js';

// -----------------------------------------------------------------------------
// CLI Entry Point
// -----------------------------------------------------------------------------
if (require.main === module) {
    (async () => {
        resetTimings();
        time("start");
        
        const { deprecationWarnings } = runMigrations(process.cwd());
        if (deprecationWarnings.length > 0) {
            await showDeprecationWarnings(deprecationWarnings);
        }
        
        const args = process.argv.slice(2);
        
        time("parseArgs");
        // Simple argument parsing to detect mode
        const modeIndex = args.indexOf('--mode');
        const mode = modeIndex !== -1 && args.length > modeIndex + 1 ? args[modeIndex + 1] : 'interactive';

        if (mode === 'rpc') {
            time("initRpc");
            // Run in headless RPC mode
            const rpcServer = new RpcServer(process.cwd());
            rpcServer.start();
            time("rpcStarted");
            printTimings();
        } else {
            time("initApp");
            // Run in standard interactive TUI mode
            const app = new VimaiApp(process.cwd());
            app.run();
            time("appStarted");
            printTimings();
        }
    })();
}
