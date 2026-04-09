import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import * as fs from 'fs-extra';
import * as path from 'path';
import * as os from 'os';
import { ConfigManager } from '../../src/core/config';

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
`;
        const configPath = path.join(testDir, 'vimai.toml');
        await fs.writeFile(configPath, tomlContent);

        const config = await ConfigManager.load(configPath);
        expect(config.shortcuts.split_vertical).toEqual(['ctrl+v']);
    });
});
