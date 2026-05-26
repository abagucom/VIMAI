import fs from 'fs-extra';
import path from 'path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { DefaultPackageManager } from '../../src/core/package-manager.js';
import { BuiltinPluginLoader } from '../../src/core/builtin-plugin-loader.js';
import { ConfigManager } from '../../src/core/config.js';

const TEST_DIRECTORY = path.join(process.cwd(), 'temp', 'package-manager-test');
const DUMMY_EXTENSION_DIR = path.join(process.cwd(), 'tests', 'fixtures', 'dummy-extension');

describe.skip('PackageManager & BuiltinPluginLoader Integration', () => {
    let workspaceDir: string;
    let agentDir: string;

    beforeEach(async () => {
        workspaceDir = path.join(TEST_DIRECTORY, String(Date.now()), 'workspace');
        agentDir = path.join(TEST_DIRECTORY, String(Date.now()), 'agent');
        await fs.ensureDir(workspaceDir);
        await fs.ensureDir(agentDir);
    });

    afterEach(async () => {
        await fs.remove(TEST_DIRECTORY);
    });

    it('should resolve and load a dummy local extension package', async () => {
        // Setup a mock settings adapter
        const mockSettingsManager = {
            getGlobalSettings: () => ({ packages: [DUMMY_EXTENSION_DIR] }),
            getProjectSettings: () => ({ packages: [] }),
            setPackages: () => {},
            setProjectPackages: () => {},
            getNpmCommand: () => 'npm'
        };

        const pm = new DefaultPackageManager({
            cwd: workspaceDir,
            agentDir,
            settingsManager: mockSettingsManager as any
        });

        // 1. Resolve packages
        const resolvedPaths = await pm.resolve();
        const extensionPaths = resolvedPaths.extensions.map(e => e.path);

        // Verify the package manager found the plugin file
        expect(extensionPaths.length).toBeGreaterThan(0);
        expect(extensionPaths[0].endsWith('dummy.plugin.js')).toBe(true);

        // 2. Load plugins dynamically
        const config = ConfigManager.defaults();
        const loadResult = await BuiltinPluginLoader.loadPlugins({
            workspaceRoot: workspaceDir,
            outputDefault: 'explorer',
            config,
            skills: [],
            promptTemplates: [],
            requestRender: () => undefined,
        }, undefined, extensionPaths);

        // Verify that the plugin loaded properly
        expect(loadResult.errors).toEqual([]);
        const loadedPluginIds = loadResult.plugins.map(p => p.id);
        expect(loadedPluginIds).toContain('dummy-extension');

        // Verify plugin functionality
        const dummyPlugin = loadResult.plugins.find(p => p.id === 'dummy-extension');
        expect(dummyPlugin).toBeDefined();
        expect(dummyPlugin!.renderLines(10, 10)).toEqual(['Dummy Extension Line 1']);
    });
});
