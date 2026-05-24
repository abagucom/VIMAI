#!/usr/bin/env node
import { VimaiApp } from './app/app.js';
import { RpcServer } from './rpc/rpc.server.js';
import { parseArgs } from 'util';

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
    const args = process.argv.slice(2);
    
    // Simple argument parsing to detect mode
    const modeIndex = args.indexOf('--mode');
    const mode = modeIndex !== -1 && args.length > modeIndex + 1 ? args[modeIndex + 1] : 'interactive';

    if (mode === 'rpc') {
        // Run in headless RPC mode
        const rpcServer = new RpcServer(process.cwd());
        rpcServer.start();
    } else {
        // Run in standard interactive TUI mode
        const app = new VimaiApp(process.cwd());
        app.run();
    }
}
