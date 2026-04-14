import fs from 'fs';
import path from 'path';
import * as ts from 'typescript';
import { describe, expect, it } from 'vitest';

const APP_SOURCE_ROOT = 'src/app';
const PLUGIN_SOURCE_ROOT = 'plugins';

const SPECIAL_TEST_FILE_MAP: Record<string, string[]> = {
    'src/app/app.ts': ['tests/app.test.ts', 'tests/app/app.test.ts'],
    'src/app/event.manager.ts': ['tests/app/event.manager.test.ts'],
    'src/app/input-dispatch.ts': ['tests/core/input.test.ts'],
    'src/app/rendering.ts': ['tests/app/rendering.test.ts'],
};

function walkTypeScriptFiles(dirPath: string): string[] {
    const entries = fs.readdirSync(dirPath, { withFileTypes: true });
    const files: string[] = [];

    for (const entry of entries) {
        const childPath = path.join(dirPath, entry.name);
        if (entry.isDirectory()) {
            files.push(...walkTypeScriptFiles(childPath));
            continue;
        }

        if (entry.isFile() && childPath.endsWith('.ts') && !childPath.endsWith('.d.ts')) {
            files.push(childPath);
        }
    }

    return files;
}

function toWorkspacePath(filePath: string): string {
    return path.relative(process.cwd(), filePath).split(path.sep).join('/');
}

function hasExecutableMembers(filePath: string): boolean {
    const source = ts.createSourceFile(filePath, fs.readFileSync(filePath, 'utf8'), ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
    let hasExecutableMember = false;

    const visit = (node: ts.Node): void => {
        if (
            ts.isFunctionDeclaration(node)
            || ts.isMethodDeclaration(node)
            || ts.isConstructorDeclaration(node)
        ) {
            hasExecutableMember = true;
            return;
        }

        ts.forEachChild(node, visit);
    };

    visit(source);
    return hasExecutableMember;
}

function pluginTestCandidates(sourcePath: string): string[] {
    const relativePluginPath = sourcePath.replace(/^plugins\//, '');
    const pluginDir = path.dirname(relativePluginPath);
    const baseName = path.basename(relativePluginPath, '.ts');
    const candidates = new Set<string>();

    candidates.add(`tests/plugins/${pluginDir}/${baseName}.test.ts`);

    if (baseName.endsWith('.plugin')) {
        candidates.add(`tests/plugins/${pluginDir}/${baseName.replace(/\.plugin$/, '')}.test.ts`);
    }

    return [...candidates];
}

function appTestCandidates(sourcePath: string): string[] {
    if (SPECIAL_TEST_FILE_MAP[sourcePath]) {
        return SPECIAL_TEST_FILE_MAP[sourcePath];
    }

    const baseName = path.basename(sourcePath, '.ts');
    return [
        `tests/app/${baseName}.test.ts`,
        `tests/${baseName}.test.ts`,
    ];
}

function expectedTestFilesFor(sourcePath: string): string[] {
    if (sourcePath.startsWith(`${APP_SOURCE_ROOT}/`)) {
        return appTestCandidates(sourcePath);
    }

    if (sourcePath.startsWith(`${PLUGIN_SOURCE_ROOT}/`)) {
        return pluginTestCandidates(sourcePath);
    }

    return [];
}

describe('Coverage audit', () => {
    it('requires a corresponding test file for every method-bearing app and plugin source file', () => {
        const sourceFiles = [
            ...walkTypeScriptFiles(APP_SOURCE_ROOT),
            ...walkTypeScriptFiles(PLUGIN_SOURCE_ROOT),
        ].map(toWorkspacePath);

        const missing = sourceFiles
            .filter(sourcePath => hasExecutableMembers(sourcePath))
            .map(sourcePath => ({
                sourcePath,
                candidates: expectedTestFilesFor(sourcePath),
            }))
            .filter(({ candidates }) => candidates.length === 0 || !candidates.some(candidate => fs.existsSync(candidate)));

        expect(missing).toEqual([]);
    });
});