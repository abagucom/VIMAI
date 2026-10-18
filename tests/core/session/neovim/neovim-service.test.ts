import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import { NeovimService, VimService } from '../../../../src/session-jobs/neovim.service.js';
import fs from 'fs-extra';
import * as os from 'os';
import * as path from 'path';

type NeovimConfig = Parameters<typeof NeovimService.buildLaunchCommand>[1];

function createNeovimConfig(overrides: Partial<NeovimConfig> = {}): NeovimConfig {
    return {
        enabled: true,
        app_name: 'vimai',
        base_command: 'nvim -p',
        auto_install: true,
        format_on_save: true,
        extra_mason_packages: [],
        custom_lua_files: [],
        lsp_settings: {},
        languages: [],
        ...overrides,
    };
}

describe('NeovimService', () => {
    let testDir: string;

    beforeEach(async () => {
        testDir = await fs.mkdtemp(path.join(os.tmpdir(), 'vimai-nvim-'));
        await fs.ensureDir(path.join(testDir, 'runtime', 'nvim', 'lua', 'vimai'));
        await fs.writeFile(path.join(testDir, 'runtime', 'nvim', 'init.lua'), 'require("vimai.core").setup()');
        await fs.writeFile(path.join(testDir, 'runtime', 'nvim', 'lua', 'vimai', 'core.lua'), 'return {}');
    });

    afterEach(async () => {
        await fs.remove(testDir);
    });

    it('buildLaunchCommand generates env vars', () => {
        const config = createNeovimConfig({ app_name: 'test', base_command: 'nvim' });
        const cmd = NeovimService.buildLaunchCommand('/root', config);
        expect(cmd).toContain('XDG_CONFIG_HOME=/root/.vimai/nvim/config');
        expect(cmd).toContain('NVIM_APPNAME=test');
        expect(cmd).toContain('nvim');
    });

    it('rewriteCommandForWorkspace resolves the managed placeholder and legacy commands', () => {
        const config = createNeovimConfig({ app_name: 'vimai', base_command: 'nvim -p' });
        expect(NeovimService.rewriteCommandForWorkspace('/workspace', config, '${managed_neovim_command}')).toContain('XDG_CONFIG_HOME=/workspace/.vimai/nvim/config');
        expect(NeovimService.rewriteCommandForWorkspace('/workspace', config, 'NVIM_APPNAME=vimai nvim -p file.ts')).toContain('file.ts');
    });

    it('buildOpenCommand quotes paths and pane commands support preview vs open', () => {
        expect(NeovimService.buildOpenCommand('NVIM_APPNAME=vimai nvim -p', "dir with space/it's.ts")).toBe("NVIM_APPNAME=vimai nvim -p 'dir with space/it'\\''s.ts'");
        expect(NeovimService.buildPaneOpenCommand("dir/it's.ts", false)).toBe("\x1b:execute 'hide edit ' . fnameescape('dir/it''s.ts')");
        expect(NeovimService.buildPaneOpenCommand("dir/it's.ts", true)).toBe("\x1b:execute 'tab drop ' . fnameescape('dir/it''s.ts')");
        expect(NeovimService.isLaunchCommand('NVIM_APPNAME=vimai nvim -p')).toBe(true);
        expect(NeovimService.isLaunchCommand('vim')).toBe(true);
        expect(NeovimService.isLaunchCommand('vim -n -p')).toBe(true);
        expect(NeovimService.isLaunchCommand('vim -p')).toBe(true);
        expect(NeovimService.isLaunchCommand('bash')).toBe(false);
        expect(VimService).toBe(NeovimService);
    });

    it('rewriteCommandForWorkspace resolves the managed vim placeholder', () => {
        const config = createNeovimConfig({ app_name: 'vimai', base_command: 'vim -n -p' });
        expect(NeovimService.rewriteCommandForWorkspace('/workspace', config, '${managed_vim_command}')).toContain('vim -n -p');
    });

    it('ensureRuntime prepares the managed runtime config directory', async () => {
        const config = createNeovimConfig({
            app_name: 'test',
            base_command: 'nvim -p',
            extra_mason_packages: ['stylua'],
            custom_lua_files: ['lua/custom.lua'],
        });

        await NeovimService.ensureRuntime(testDir, config);

        expect(await fs.pathExists(path.join(testDir, '.vimai', 'nvim', 'config', 'test'))).toBe(true);
        expect(await fs.pathExists(path.join(testDir, '.vimai', 'nvim', 'config', 'test', 'vimai.runtime.json'))).toBe(false);
    });
});
