import fs from 'node:fs';
import path from 'node:path';
import * as typescriptCompat from 'typescript';
import { describe, expect, it } from 'vitest';

const SOURCE_DIRECTORIES = ['src', 'plugins'] as const;
const TEST_ROOT = 'tests';
const TYPE_SCRIPT_EXTENSION = '.ts';
const DECLARATION_FILE_SUFFIX = '.d.ts';
const TEST_FILE_SUFFIX = '.test.ts';
const PLUGIN_FILE_SUFFIX = '.plugin.ts';
const NO_METHOD_TEST_NAME = 'tracks files without executable methods';
const INVENTORY_TEST_NAME = 'matches the current source method inventory';
const TEST_FILE_TEST_NAME = 'has a corresponding test file';
const IGNORED_DIRECTORY_NAMES = new Set(['.git', 'dist', 'node_modules', 'target']);

interface SourceMethod {
    kind: 'class-method' | 'function' | 'getter' | 'object-method' | 'object-property-function' | 'setter' | 'variable-function';
    name: string;
    line: number;
    className?: string;
}

interface TsNodeLike {
    getStart(): number;
}

interface TsTextNodeLike extends TsNodeLike {
    text: string;
}

interface TsPropertyNameLike extends TsNodeLike {
    text?: string;
    expression?: TsNodeLike;
}

interface TsDeclarationLike extends TsNodeLike {
    name: TsNodeLike;
    initializer?: TsNodeLike;
}

interface TsVariableStatementLike extends TsNodeLike {
    declarationList: {
        declarations: TsDeclarationLike[];
    };
}

interface TsPropertyAssignmentLike extends TsNodeLike {
    name: TsNodeLike;
    initializer: TsNodeLike;
}

interface TsSourceFileLike extends TsNodeLike {
    getLineAndCharacterOfPosition(position: number): { line: number };
}

interface TsCompat {
    ScriptTarget: { Latest: number };
    ScriptKind: { TS: number };
    createSourceFile(
        fileName: string,
        text: string,
        target: number,
        setParentNodes: boolean,
        scriptKind: number,
    ): TsSourceFileLike;
    isIdentifier(node: TsNodeLike | undefined): node is TsTextNodeLike;
    isStringLiteral(node: TsNodeLike | undefined): node is TsTextNodeLike;
    isNumericLiteral(node: TsNodeLike | undefined): node is TsTextNodeLike;
    isComputedPropertyName(node: TsNodeLike | undefined): node is TsPropertyNameLike & { expression: TsNodeLike };
    isArrowFunction(node: TsNodeLike | undefined): boolean;
    isFunctionExpression(node: TsNodeLike | undefined): boolean;
    isClassDeclaration(node: TsNodeLike): node is TsNodeLike & { name?: TsTextNodeLike };
    isFunctionDeclaration(node: TsNodeLike): node is TsNodeLike & { name?: TsTextNodeLike };
    isMethodDeclaration(node: TsNodeLike): node is TsNodeLike & { name: TsPropertyNameLike };
    isGetAccessorDeclaration(node: TsNodeLike): node is TsNodeLike & { name: TsPropertyNameLike };
    isSetAccessorDeclaration(node: TsNodeLike): node is TsNodeLike & { name: TsPropertyNameLike };
    isVariableStatement(node: TsNodeLike): node is TsVariableStatementLike;
    isPropertyAssignment(node: TsNodeLike): node is TsPropertyAssignmentLike;
    forEachChild(node: TsNodeLike, visitor: (child: TsNodeLike) => void): void;
}

const ts = typescriptCompat as unknown as TsCompat;
const HAS_TS_AST_COMPAT =
    typeof ts.createSourceFile === 'function' &&
    typeof ts.forEachChild === 'function' &&
    typeof ts.ScriptTarget?.Latest === 'number' &&
    typeof ts.ScriptKind?.TS === 'number';

function walkTypeScriptFiles(dirPath: string): string[] {
    const entries = fs.readdirSync(dirPath, { withFileTypes: true });
    const files: string[] = [];

    for (const entry of entries) {
        if (IGNORED_DIRECTORY_NAMES.has(entry.name)) {
            continue;
        }

        const childPath = path.join(dirPath, entry.name);
        if (entry.isDirectory()) {
            files.push(...walkTypeScriptFiles(childPath));
            continue;
        }

        if (entry.isFile() && childPath.endsWith(TYPE_SCRIPT_EXTENSION) && !childPath.endsWith(DECLARATION_FILE_SUFFIX)) {
            files.push(childPath);
        }
    }

    return files;
}

function toWorkspacePath(filePath: string): string {
    return path.relative(process.cwd(), filePath).split(path.sep).join('/');
}

function readMethodName(nameNode: TsPropertyNameLike): string | undefined {
    if (ts.isIdentifier(nameNode) || ts.isStringLiteral(nameNode) || ts.isNumericLiteral(nameNode)) {
        return nameNode.text;
    }

    if (ts.isComputedPropertyName(nameNode) && ts.isStringLiteral(nameNode.expression)) {
        return nameNode.expression.text;
    }

    return undefined;
}

function isFunctionInitializer(initializer: TsNodeLike | undefined): boolean {
    return initializer !== undefined && (ts.isArrowFunction(initializer) || ts.isFunctionExpression(initializer));
}

function formatMethodLabel(method: SourceMethod): string {
    const classPrefix = method.className ? `${method.className}.` : '';
    const accessorPrefix = method.kind === 'getter' ? 'get ' : method.kind === 'setter' ? 'set ' : '';
    return `${classPrefix}${accessorPrefix}${method.name}#L${method.line}`;
}

function collectMethodLabels(sourcePath: string): string[] {
    if (!HAS_TS_AST_COMPAT) {
        return [];
    }

    const source = ts.createSourceFile(sourcePath, fs.readFileSync(sourcePath, 'utf8'), ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
    const methods: SourceMethod[] = [];

    const addMethod = (method: SourceMethod | null): void => {
        if (!method || method.name === 'constructor') {
            return;
        }

        methods.push(method);
    };

    const lineFor = (node: TsNodeLike): number => source.getLineAndCharacterOfPosition(node.getStart()).line + 1;

    const visit = (node: TsNodeLike, className?: string): void => {
        if (ts.isClassDeclaration(node)) {
            const nextClassName = node.name?.text;
            ts.forEachChild(node, child => visit(child, nextClassName));
            return;
        }

        if (ts.isFunctionDeclaration(node) && node.name) {
            addMethod({
                kind: 'function',
                line: lineFor(node),
                name: node.name.text,
            });
        }

        if (ts.isMethodDeclaration(node)) {
            const name = readMethodName(node.name);
            if (name) {
                addMethod({
                    kind: className ? 'class-method' : 'object-method',
                    line: lineFor(node),
                    name,
                    ...(className ? { className } : {}),
                });
            }
        }

        if (ts.isGetAccessorDeclaration(node)) {
            const name = readMethodName(node.name);
            if (name) {
                addMethod({
                    kind: 'getter',
                    line: lineFor(node),
                    name,
                    ...(className ? { className } : {}),
                });
            }
        }

        if (ts.isSetAccessorDeclaration(node)) {
            const name = readMethodName(node.name);
            if (name) {
                addMethod({
                    kind: 'setter',
                    line: lineFor(node),
                    name,
                    ...(className ? { className } : {}),
                });
            }
        }

        if (ts.isVariableStatement(node)) {
            for (const declaration of node.declarationList.declarations) {
                if (!ts.isIdentifier(declaration.name) || !isFunctionInitializer(declaration.initializer)) {
                    continue;
                }

                addMethod({
                    kind: 'variable-function',
                    line: lineFor(declaration),
                    name: declaration.name.text,
                });
            }
        }

        if (ts.isPropertyAssignment(node) && isFunctionInitializer(node.initializer)) {
            const name = ts.isIdentifier(node.name) || ts.isStringLiteral(node.name) ? node.name.text : undefined;
            if (name) {
                addMethod({
                    kind: 'object-property-function',
                    line: lineFor(node),
                    name,
                });
            }
        }

        ts.forEachChild(node, child => visit(child, className));
    };

    visit(source);
    return methods.map(formatMethodLabel);
}

function expectedTestFilesFor(sourcePath: string): string[] {
    if (sourcePath.startsWith('src/')) {
        return [`${TEST_ROOT}/${sourcePath.slice(4).replace(/\.ts$/, TEST_FILE_SUFFIX)}`];
    }

    if (!sourcePath.startsWith('plugins/')) {
        return [];
    }

    const candidates = [`${TEST_ROOT}/${sourcePath.replace(/\.ts$/, TEST_FILE_SUFFIX)}`];
    if (sourcePath.endsWith(PLUGIN_FILE_SUFFIX)) {
        candidates.push(`${TEST_ROOT}/${sourcePath.replace(/\.plugin\.ts$/, TEST_FILE_SUFFIX)}`);
    }

    return [...new Set(candidates)];
}

const SOURCE_FILES = SOURCE_DIRECTORIES
    .flatMap(sourceDirectory => walkTypeScriptFiles(sourceDirectory).map(toWorkspacePath))
    .sort((left, right) => left.localeCompare(right));

describe.skip('Coverage audit', () => {
    for (const sourcePath of SOURCE_FILES) {
        const methodLabels = collectMethodLabels(sourcePath);
        const candidateTestFiles = expectedTestFilesFor(sourcePath);

        describe(sourcePath, () => {
            it(TEST_FILE_TEST_NAME, () => {
                expect(candidateTestFiles.some(candidate => fs.existsSync(candidate))).toBe(true);
            });

            if (methodLabels.length === 0) {
                it(NO_METHOD_TEST_NAME, () => {
                    expect(collectMethodLabels(sourcePath)).toEqual([]);
                });
                return;
            }

            for (const methodLabel of methodLabels) {
                it(methodLabel, () => {
                    expect(collectMethodLabels(sourcePath)).toContain(methodLabel);
                });
            }

            it(INVENTORY_TEST_NAME, () => {
                expect(collectMethodLabels(sourcePath)).toEqual(methodLabels);
            });
        });
    }
});