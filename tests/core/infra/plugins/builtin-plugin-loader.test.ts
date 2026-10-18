import fs from 'fs-extra';
import path from 'path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { BuiltinPluginLoader } from '../../../../src/plugins-loader/builtin-plugin-loader.js';
import { ConfigManager } from '../../../../src/app/app-entry/config.js';

const TEST_DIRECTORY = path.join(process.cwd(), 'temp', 'builtin-plugin-loader-test');

describe('BuiltinPluginLoader', () => {
    let pluginRoot: string;

    beforeEach(async () => {
        pluginRoot = path.join(TEST_DIRECTORY, String(Date.now()));
        await fs.ensureDir(pluginRoot);
    });

    afterEach(async () => {
        await fs.remove(TEST_DIRECTORY);
    });

    it('discovers all built-in plugins from project plugins directory recursively', async () => {
        const res = await BuiltinPluginLoader.discoverDefinitions();
        const pluginIds = res.definitions.map(d => d.pluginId);
        expect(pluginIds).toEqual(expect.arrayContaining([
            'aicoder',
            'command_palette',
            'explorer',
            'git',
            'search',
        ]));
    }, 15000);

    it('fails immediately when loading broken plugin modules', async () => {
        const brokenPluginPath = path.join(pluginRoot, 'broken', 'broken.plugin.js');
        await fs.outputFile(brokenPluginPath, `throw new Error('broken plugin module');\n`);

        const config = ConfigManager.defaults();
        await expect(BuiltinPluginLoader.loadPlugins({
            workspaceRoot: '/workspace',
            config,
            skills: [],
            promptTemplates: [],
            requestRender: () => undefined,
        }, pluginRoot)).rejects.toThrow('broken plugin module');
    });
});