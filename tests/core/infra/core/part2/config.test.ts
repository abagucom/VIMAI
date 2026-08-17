import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import fs from 'fs-extra';
import * as path from 'path';
import * as os from 'os';
import { ConfigManager } from '../../../../../src/app/core/entry/config.js';

const TEST_AICODER_ENDPOINT_ENV = 'VIMAI_TEST_AICODER_ENDPOINT';

describe('ConfigManager', () => {
    let testDir: string;
    let previousTestEndpointEnv: string | undefined;

    beforeEach(async () => {
        testDir = path.join(os.tmpdir(), `vimai-test-${Date.now()}`);
        await fs.ensureDir(testDir);
        previousTestEndpointEnv = process.env[TEST_AICODER_ENDPOINT_ENV];
        delete process.env[TEST_AICODER_ENDPOINT_ENV];
    });

    afterEach(async () => {
        if (previousTestEndpointEnv === undefined) {
            delete process.env[TEST_AICODER_ENDPOINT_ENV];
        } else {
            process.env[TEST_AICODER_ENDPOINT_ENV] = previousTestEndpointEnv;
        }

        await fs.remove(testDir);
    });

    it('shortcut bindings deserialize from single string or list', async () => {
        const tomlContent = `
[shortcuts]
base_shortcut = "alt+shift"
split_vertical = "j"
split_horizontal = ["j", "down"]

[aicoder]
navigate_down_shortcut = ["down", "\${base_shortcut}+j"]
send_shortcut = "enter"
menu_shortcut = ["space", "\${base_shortcut}+o"]
`;
        const configPath = path.join(testDir, 'vimai.toml');
        await fs.writeFile(configPath, tomlContent);

        const config = await ConfigManager.load(configPath);
        expect(config.shortcuts.split_vertical).toEqual(['j']);
        expect(config.shortcuts.split_horizontal).toEqual(['j', 'down']);
        expect(config.aicoder.navigate_down_shortcut).toEqual(['down', 'alt+shift+j']);
        expect(config.aicoder.send_shortcut).toEqual(['enter']);
        expect(config.aicoder.menu_shortcut).toEqual(['space', 'alt+shift+o']);
    });

    it('shortcut placeholders are expanded', async () => {
        const tomlContent = `
[shortcuts]
base_shortcut = "ctrl"
split_vertical = "\${base_shortcut}+v"

[explorer.shortcuts]
tree_parent = ["\${base_shortcut}+h", "left"]
tree_open_prefix = "\${base_shortcut}+o"
`;
        const configPath = path.join(testDir, 'vimai.toml');
        await fs.writeFile(configPath, tomlContent);

        const config = await ConfigManager.load(configPath);
        expect(config.shortcuts.split_vertical).toEqual(['ctrl+v']);
        expect(config.explorer.shortcuts.tree_parent).toEqual(['ctrl+h', 'left']);
        expect(config.explorer.shortcuts.tree_open_prefix).toEqual(['ctrl+o']);
    });

    it('fills missing sections from the bundled vimai template', async () => {
        const tomlContent = `
[shortcuts]
base_shortcut = "ctrl"
`;
        const configPath = path.join(testDir, 'vimai.toml');
        await fs.writeFile(configPath, tomlContent);

        const config = await ConfigManager.load(configPath);
        expect(config.commands.pane1_left).toBe('explorer');
        expect(config.state.load_state_file).toBe(false);
        expect(config.shortcuts.search).toEqual(['ctrl+f']);
        expect(config.explorer.shortcuts.tree_remove_external).toEqual(['x']);
    });

    it('loads nested migration config sections', async () => {
        const tomlContent = `
[search.flags]
case_insensitive = "-i"
whole_word = "-w"

[output]
logs_pane_line_count = 100

[git]
default_path = "/tmp"

[neovim]
format_on_save = false
extra_mason_packages = ["stylua"]
custom_lua_files = ["lua/custom.lua"]

[[neovim.languages]]
id = "lua"
treesitter = ["lua"]
lsp_servers = ["lua_ls"]
formatters = ["stylua"]
`;
        const configPath = path.join(testDir, 'vimai.toml');
        await fs.writeFile(configPath, tomlContent);

        const config = await ConfigManager.load(configPath);
        expect(config.commands.pane2_right_top).toBe('${managed_neovim_command}');
        expect(config.search.flags.case_insensitive).toBe('-i');
        expect(config.output.logs_pane_line_count).toBe(100);
        expect(config.git.default_path).toBe('/tmp');
        expect(config.neovim.format_on_save).toBe(false);
        expect(config.neovim.extra_mason_packages).toEqual(['stylua']);
        expect(config.neovim.custom_lua_files).toEqual(['lua/custom.lua']);
        expect(config.neovim.languages.some((language: { id: string }) => language.id === 'lua')).toBe(true);
    });

    it('loads the aicoder endpoint from env.dev placeholders', async () => {
        const tomlContent = `
[aicoder]
endpoint = "\${env:${TEST_AICODER_ENDPOINT_ENV}}"
`;
        const configPath = path.join(testDir, 'vimai.toml');
        const envPath = path.join(testDir, 'env.dev');
        await fs.writeFile(configPath, tomlContent);
        await fs.writeFile(envPath, `${TEST_AICODER_ENDPOINT_ENV}=http://127.0.0.1:22440/api/generate\n`);

        const config = await ConfigManager.load(configPath);
        expect(config.aicoder.endpoint).toBe('http://127.0.0.1:22440/api/generate');
    });

    it('falls back when an env placeholder default is provided', async () => {
        const tomlContent = `
[aicoder]
endpoint = "\${env:${TEST_AICODER_ENDPOINT_ENV}:-http://127.0.0.1:11434/api/generate}"
`;
        const configPath = path.join(testDir, 'vimai.toml');
        await fs.writeFile(configPath, tomlContent);

        const config = await ConfigManager.load(configPath);
        expect(config.aicoder.endpoint).toBe('http://127.0.0.1:11434/api/generate');
    });

    it('loads and overrides placeholders from .env over env.dev', async () => {
        const tomlContent = `
[aicoder]
endpoint = "\${env:${TEST_AICODER_ENDPOINT_ENV}}"
`;
        const configPath = path.join(testDir, 'vimai.toml');
        const envDevPath = path.join(testDir, 'env.dev');
        const dotEnvPath = path.join(testDir, '.env');
        await fs.writeFile(configPath, tomlContent);
        await fs.writeFile(envDevPath, `${TEST_AICODER_ENDPOINT_ENV}=http://127.0.0.1:1111/api\n`);
        await fs.writeFile(dotEnvPath, `${TEST_AICODER_ENDPOINT_ENV}=http://127.0.0.1:2222/api\n`);

        const config = await ConfigManager.load(configPath);
        expect(config.aicoder.endpoint).toBe('http://127.0.0.1:2222/api');
    });
});
