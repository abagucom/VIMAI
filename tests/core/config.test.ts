import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import fs from 'fs-extra';
import * as path from 'path';
import * as os from 'os';
import { ConfigManager } from '../../src/core/config.js';

describe('ConfigManager', () => {
    let testDir: string;

    beforeEach(async () => {
        testDir = path.join(os.tmpdir(), `vimai-test-${Date.now()}`);
        await fs.ensureDir(testDir);
    });

    afterEach(async () => {
        await fs.remove(testDir);
    });

    it('shortcut bindings deserialize from single string or list', async () => {
        const tomlContent = `
[shortcuts]
base_shortcut = "alt+shift"
split_vertical = "j"
split_horizontal = ["j", "down"]
`;
        const configPath = path.join(testDir, 'vimai.toml');
        await fs.writeFile(configPath, tomlContent);

        const config = await ConfigManager.load(configPath);
        expect(config.shortcuts.split_vertical).toEqual(['j']);
        expect(config.shortcuts.split_horizontal).toEqual(['j', 'down']);
    });

    it('shortcut placeholders are expanded', async () => {
        const tomlContent = `
[shortcuts]
base_shortcut = "ctrl"
split_vertical = "\${base_shortcut}+v"

[explorer.shortcuts]
tree_parent = ["\${base_shortcut}+h", "left"]
`;
        const configPath = path.join(testDir, 'vimai.toml');
        await fs.writeFile(configPath, tomlContent);

        const config = await ConfigManager.load(configPath);
        expect(config.shortcuts.split_vertical).toEqual(['ctrl+v']);
        expect(config.explorer.shortcuts.tree_parent).toEqual(['ctrl+h', 'left']);
    });

    it('loads nested migration config sections', async () => {
        const tomlContent = `
[search.flags]
case_insensitive = "-i"
whole_word = "-w"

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
        expect(config.git.default_path).toBe('/tmp');
        expect(config.neovim.format_on_save).toBe(false);
        expect(config.neovim.extra_mason_packages).toEqual(['stylua']);
        expect(config.neovim.custom_lua_files).toEqual(['lua/custom.lua']);
        expect(config.neovim.languages.some(language => language.id === 'lua')).toBe(true);
    });
});
