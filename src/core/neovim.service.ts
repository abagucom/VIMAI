import * as path from 'path';
import * as fs from 'fs-extra';
import { Config } from './config.js';

export class NeovimService {
    private static WORKSPACE_RUNTIME_ROOT_DIR = '.vimai';
    private static WORKSPACE_NEOVIM_DIRECTORY = 'nvim';

    static async ensureRuntime(cwd: string, config: any): Promise<void> {
        if (!config.enabled) return;

        const runtimeDir = path.join(cwd, this.WORKSPACE_RUNTIME_ROOT_DIR, this.WORKSPACE_NEOVIM_DIRECTORY);
        await fs.ensureDir(runtimeDir);
        
        // Setup XDG directories for isolated config
        const xdgConfig = path.join(runtimeDir, 'config');
        const xdgData = path.join(runtimeDir, 'data');
        const xdgState = path.join(runtimeDir, 'state');
        const xdgCache = path.join(runtimeDir, 'cache');

        await Promise.all([
            fs.ensureDir(xdgConfig),
            fs.ensureDir(xdgData),
            fs.ensureDir(xdgState),
            fs.ensureDir(xdgCache)
        ]);

        // In a real migration, we'd copy templates from runtime/nvim to xdgConfig
        const templateSrc = path.join(process.cwd(), 'runtime', 'nvim');
        if (await fs.pathExists(templateSrc)) {
            await fs.copy(templateSrc, xdgConfig, { overwrite: false });
        }
    }

    static buildLaunchCommand(cwd: string, config: any): string {
        const runtimeDir = path.join(cwd, this.WORKSPACE_RUNTIME_ROOT_DIR, this.WORKSPACE_NEOVIM_DIRECTORY);
        const xdgConfig = path.join(runtimeDir, 'config');
        const xdgData = path.join(runtimeDir, 'data');
        const xdgState = path.join(runtimeDir, 'state');
        const xdgCache = path.join(runtimeDir, 'cache');

        const env = [
            `XDG_CONFIG_HOME="${xdgConfig}"`,
            `XDG_DATA_HOME="${xdgData}"`,
            `XDG_STATE_HOME="${xdgState}"`,
            `XDG_CACHE_HOME="${xdgCache}"`,
            `NVIM_APPNAME="${config.app_name}"`
        ].join(' ');

        return `${env} ${config.base_command}`;
    }
}
