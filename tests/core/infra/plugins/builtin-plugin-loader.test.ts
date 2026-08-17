import fs from 'fs-extra';
import path from 'path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { BuiltinPluginLoader } from '../../../../src/core/plugins/plugin-mgr/manager/builtin-plugin-loader.js';
import { ConfigManager } from '../../../../src/app/core/entry/config.js';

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

    it('loads valid plugins while reporting broken plugin modules', async () => {
        const goodPluginPath = path.join(pluginRoot, 'good', 'good.plugin.js');
        const brokenPluginPath = path.join(pluginRoot, 'broken', 'broken.plugin.js');

        await fs.outputFile(goodPluginPath, `
exports.pluginId = 'good';
exports.pluginOrder = 10;
exports.createBuiltinPlugin = function createBuiltinPlugin() {
    return {
        id: 'good',
        label: 'good',
        commandLabel() { return 'good'; },
        renderLines() { return []; },
        handleKey() { return []; },
        handleClick() { return []; },
        restoreState() {},
        persistState() { return {}; },
    };
};
`);
        await fs.outputFile(brokenPluginPath, `throw new Error('broken plugin module');\n`);

        const config = ConfigManager.defaults();
        const result = await BuiltinPluginLoader.loadPlugins({
            workspaceRoot: '/workspace',
            outputDefault: 'explorer',
            config,
            skills: [],
            promptTemplates: [],
            requestRender: () => undefined,
        }, pluginRoot);

        expect(result.plugins.map(plugin => plugin.id)).toEqual(['good']);
        expect(result.errors.some(error => error.includes('broken plugin module'))).toBe(true);
    });
});