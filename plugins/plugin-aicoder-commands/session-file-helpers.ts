import fs from 'fs-extra';
import path from 'path';

export const AICODER_RECENT_SESSION_LIMIT = 5;
export const AICODER_TEMP_SESSION_DIR = 'temp';
export const AICODER_CHANGELOG_FILE_LIMIT = 5;
export const AICODER_CHANGELOG_LINE_LIMIT = 8;

export const AICODER_SUPPORTED_SLASH_COMMAND_NAMES = new Set([
    'settings',
    'model',
    'scoped-models',
    'export',
    'import',
    'copy',
    'login',
    'logout',
    'name',
    'session',
    'changelog',
    'hotkeys',
    'fork',
    'clone',
    'tree',
    'new',
    'compact',
    'resume',
    'reload',
    'quit',
]);

export const AICODER_IMPORT_USAGE = 'Usage: /import <session.jsonl>';
export const AICODER_RESUME_USAGE = 'Usage: /resume <session.jsonl>';
export const AICODER_FORK_USAGE = 'Usage: /fork <node-id>';
export const AICODER_SCOPED_MODELS_USAGE = 'Usage: /scoped-models <model-id...>|reset';
export const AICODER_LOGIN_USAGE = 'Usage: /login <provider> <api-key>';
export const AICODER_LOGOUT_USAGE = 'Usage: /logout [provider]';
export const AICODER_NO_ASSISTANT_COPY = 'No assistant response is available to copy yet.';
export const AICODER_QUIT_HINT = 'Use Ctrl+C in the terminal to quit VIMAI.';

export function parseCommandArgs(raw: string): string[] {
    return raw.trim().split(/\s+/).filter(Boolean);
}

export function parseSlashCommand(text: string): { name: string; argsText: string } {
    const trimmedText = text.trim();
    const firstSpaceIndex = trimmedText.indexOf(' ');

    return {
        name: (firstSpaceIndex === -1 ? trimmedText.slice(1) : trimmedText.slice(1, firstSpaceIndex)).toLowerCase(),
        argsText: firstSpaceIndex === -1 ? '' : trimmedText.slice(firstSpaceIndex + 1).trim(),
    };
}

export function resolveSlashCommandPath(cwd: string, rawPath: string): string {
    if (path.isAbsolute(rawPath)) {
        return path.normalize(rawPath);
    }

    return path.resolve(cwd || process.cwd(), rawPath);
}

export async function writeTemporarySessionFile(cwd: string, sessionManager: any, generateId: () => string): Promise<string> {
    const header = sessionManager.getHeader() ?? {
        type: 'session' as const,
        version: 3,
        id: generateId(),
        timestamp: new Date().toISOString(),
        cwd: cwd || process.cwd(),
    };
    const tempDir = path.join(cwd || process.cwd(), AICODER_TEMP_SESSION_DIR);
    const tempFilePath = path.join(tempDir, `vimai-session-${Date.now()}.jsonl`);
    const content = [
        JSON.stringify(header),
        ...sessionManager.getEntries().map((entry: any) => JSON.stringify(entry)),
    ].join('\n') + '\n';

    await fs.ensureDir(tempDir);
    await fs.writeFile(tempFilePath, content, 'utf8');
    return tempFilePath;
}

export async function listRecentSessionFiles(sessionManager: any, limit: number): Promise<string[]> {
    const sessionDir = sessionManager.getSessionDir();
    if (!sessionDir || !(await fs.pathExists(sessionDir))) {
        return [];
    }

    const currentSessionFile = sessionManager.getSessionFile();
    const sessionFiles = (await fs.readdir(sessionDir))
        .filter((fileName: string) => fileName.endsWith('.jsonl'))
        .map((fileName: string) => path.join(sessionDir, fileName));

    const filesWithStats = await Promise.all(sessionFiles.map(async (filePath: string) => ({
        filePath,
        stats: await fs.stat(filePath),
    })));

    return filesWithStats
        .sort((left, right) => right.stats.mtimeMs - left.stats.mtimeMs)
        .map(entry => entry.filePath)
        .filter(filePath => filePath !== currentSessionFile)
        .slice(0, limit);
}

export function extractUnreleasedChangelogLines(content: string): string[] {
    const lines = content.split(/\r?\n/);
    const unreleasedIndex = lines.findIndex(line => /^##\s*\[?unreleased\]?/i.test(line.trim()));
    if (unreleasedIndex === -1) {
        return [];
    }

    const sectionLines: string[] = [];
    for (let index = unreleasedIndex + 1; index < lines.length; index += 1) {
        const line = lines[index];
        const trimmed = line.trim();
        if (/^##\s+/.test(trimmed)) {
            break;
        }

        if (!trimmed) {
            continue;
        }

        sectionLines.push(trimmed);
    }

    return sectionLines;
}

