import fs from 'fs-extra';
import * as os from 'os';
import * as path from 'path';
import { simpleGit } from 'simple-git';
import { ExplorerEntry, ExplorerGitStatus } from './explorer.types.js';

const GIT_CONFIG_FLAG = '-c';
const GIT_DIRECTORY_NAME = '.git';
const GIT_NO_CHANGE_STATUS = ' ';
const GIT_QUOTE_PATH_OPTION = 'core.quotepath=false';
const GIT_QUOTED_PATH_DELIMITER = '"';
const GIT_RENAME_SEPARATOR = ' -> ';
const GIT_REPO_ROOT_COMMAND = 'rev-parse';
const GIT_REPO_ROOT_FLAG = '--show-toplevel';
const GIT_STATUS_COMMAND = 'status';
const GIT_STATUS_PORCELAIN_FLAG = '--porcelain=1';
const GIT_STATUS_STAGED_ADDED = 'A';
const GIT_STATUS_UNTRACKED = '?';
const GIT_STATUS_UNTRACKED_FLAG = '--untracked-files=all';

const EXPLORER_GIT_STATUS_PRIORITY: Record<ExplorerGitStatus, number> = {
    untracked: 1,
    modified: 2,
    'staged-updated': 3,
    'staged-added': 4,
};

interface GitPorcelainEntry {
    path: string;
    index: string;
    workingTree: string;
}

export class ExplorerService {
    private gitRepoRootCache: Map<string, string | null> = new Map();
    private gitRepositoryDirectoryCache: Map<string, boolean> = new Map();

    async scanRoots(roots: string[], expanded: Set<string>): Promise<ExplorerEntry[]> {
        const items: ExplorerEntry[] = [];
        for (let i = 0; i < roots.length; i++) {
            await this.scanDir(roots[i], 0, i, expanded, items);
        }
        return items;
    }

    async scanDirectoryContents(dir: string, depth: number, rootIndex: number, expanded: Set<string>): Promise<ExplorerEntry[]> {
        const items: ExplorerEntry[] = [];
        await this.scanDir(dir, depth, rootIndex, expanded, items);
        return items;
    }

    private async scanDir(dir: string, depth: number, rootIndex: number, expanded: Set<string>, items: ExplorerEntry[]) {
        try {
            const files = await fs.readdir(dir);
            for (const file of files) {
                const fullPath = path.join(dir, file);
                let isDir = false;
                try {
                    const stat = await fs.stat(fullPath);
                    isDir = stat.isDirectory();
                } catch (e) { }

                items.push({ path: fullPath, isDir, depth, rootIndex });
                if (isDir && expanded.has(fullPath)) {
                    await this.scanDir(fullPath, depth + 1, rootIndex, expanded, items);
                }
            }
        } catch (e) { }
    }

    async createEntry(dir: string, name: string, isDir: boolean): Promise<void> {
        const fullPath = path.join(dir, name);
        if (isDir) {
            await fs.ensureDir(fullPath);
        } else {
            await fs.ensureFile(fullPath);
        }
    }

    async deleteEntry(itemPath: string): Promise<string> {
        const trashDir = path.join(os.tmpdir(), '.vimai_trash');
        await fs.ensureDir(trashDir);
        const timestamp = Date.now();
        const baseName = path.basename(itemPath);
        const trashPath = path.join(trashDir, `${timestamp}_${baseName}`);
        await fs.move(itemPath, trashPath);
        return trashPath;
    }

    async restoreEntry(trashPath: string, originalPath: string): Promise<void> {
        await fs.ensureDir(path.dirname(originalPath));
        await fs.move(trashPath, originalPath);
    }

    async resolveGitRepoRoot(targetPath: string): Promise<string | null> {
        return this.findContainingGitRepoRoot(targetPath);
    }

    async decorateGitStatuses(items: ExplorerEntry[], roots: string[]): Promise<ExplorerEntry[]> {
        if (items.length === 0) {
            return items;
        }

        const gitRepoRoots = await this.collectGitRepoRoots(items, roots);
        if (gitRepoRoots.size === 0) {
            return items;
        }

        const gitStatusByPath = new Map<string, ExplorerGitStatus>();

        for (const gitRepoRoot of gitRepoRoots) {
            const repoStatuses = await this.readGitStatuses(gitRepoRoot);
            for (const [relativePath, gitStatus] of repoStatuses.entries()) {
                const absolutePath = path.resolve(gitRepoRoot, relativePath);
                this.setGitStatus(gitStatusByPath, absolutePath, gitStatus);
                this.propagateGitStatus(gitStatusByPath, absolutePath, gitRepoRoot, gitStatus);
            }
        }

        return items.map(item => {
            const gitStatus = gitStatusByPath.get(item.path);
            return gitStatus ? { ...item, gitStatus } : item;
        });
    }

    private async collectGitRepoRoots(items: ExplorerEntry[], roots: string[]): Promise<Set<string>> {
        const gitRepoRoots = new Set<string>();

        for (const rootPath of roots) {
            const gitRepoRoot = await this.findContainingGitRepoRoot(rootPath);
            if (gitRepoRoot) {
                gitRepoRoots.add(gitRepoRoot);
            }
        }

        for (const item of items) {
            if (!item.isDir || !await this.isGitRepoRoot(item.path)) {
                continue;
            }

            gitRepoRoots.add(item.path);
        }

        return gitRepoRoots;
    }

    private async readGitStatuses(gitRepoRoot: string): Promise<Map<string, ExplorerGitStatus>> {
        try {
            const output = await simpleGit(gitRepoRoot).raw([
                GIT_CONFIG_FLAG,
                GIT_QUOTE_PATH_OPTION,
                GIT_STATUS_COMMAND,
                GIT_STATUS_PORCELAIN_FLAG,
                GIT_STATUS_UNTRACKED_FLAG,
            ]);
            return this.parseGitStatusOutput(output);
        } catch {
            return new Map();
        }
    }

    private parseGitStatusOutput(output: string): Map<string, ExplorerGitStatus> {
        const gitStatuses = new Map<string, ExplorerGitStatus>();

        for (const line of output.split('\n').map(entry => entry.replace(/\r$/, '')).filter(Boolean)) {
            const parsedEntry = this.parseGitStatusLine(line);
            if (!parsedEntry) {
                continue;
            }

            const gitStatus = this.resolveGitStatus(parsedEntry);
            if (!gitStatus) {
                continue;
            }

            this.setGitStatus(gitStatuses, parsedEntry.path, gitStatus);
        }

        return gitStatuses;
    }

    private parseGitStatusLine(line: string): GitPorcelainEntry | null {
        const rawPath = line.slice(3);
        const renamedPathIndex = rawPath.lastIndexOf(GIT_RENAME_SEPARATOR);
        const targetPath = renamedPathIndex >= 0
            ? rawPath.slice(renamedPathIndex + GIT_RENAME_SEPARATOR.length)
            : rawPath;
        const decodedPath = this.decodeGitPath(targetPath);

        if (!decodedPath) {
            return null;
        }

        return {
            path: decodedPath,
            index: line[0] ?? GIT_NO_CHANGE_STATUS,
            workingTree: line[1] ?? GIT_NO_CHANGE_STATUS,
        };
    }

    private decodeGitPath(targetPath: string): string {
        if (!targetPath.startsWith(GIT_QUOTED_PATH_DELIMITER) || !targetPath.endsWith(GIT_QUOTED_PATH_DELIMITER)) {
            return targetPath;
        }

        try {
            return JSON.parse(targetPath) as string;
        } catch {
            return targetPath.slice(1, -1);
        }
    }

    private resolveGitStatus(entry: GitPorcelainEntry): ExplorerGitStatus | null {
        if (entry.index === GIT_STATUS_UNTRACKED || entry.workingTree === GIT_STATUS_UNTRACKED) {
            return 'untracked';
        }

        if (entry.index === GIT_STATUS_STAGED_ADDED) {
            return 'staged-added';
        }

        if (entry.index !== GIT_NO_CHANGE_STATUS) {
            return 'staged-updated';
        }

        if (entry.workingTree !== GIT_NO_CHANGE_STATUS) {
            return 'modified';
        }

        return null;
    }

    private setGitStatus(gitStatusByPath: Map<string, ExplorerGitStatus>, targetPath: string, gitStatus: ExplorerGitStatus): void {
        const existingStatus = gitStatusByPath.get(targetPath);
        if (!existingStatus || EXPLORER_GIT_STATUS_PRIORITY[gitStatus] > EXPLORER_GIT_STATUS_PRIORITY[existingStatus]) {
            gitStatusByPath.set(targetPath, gitStatus);
        }
    }

    private propagateGitStatus(
        gitStatusByPath: Map<string, ExplorerGitStatus>,
        targetPath: string,
        gitRepoRoot: string,
        gitStatus: ExplorerGitStatus,
    ): void {
        let currentPath = path.dirname(targetPath);

        while (currentPath.startsWith(gitRepoRoot)) {
            this.setGitStatus(gitStatusByPath, currentPath, gitStatus);
            if (currentPath === gitRepoRoot) {
                return;
            }

            const parentPath = path.dirname(currentPath);
            if (parentPath === currentPath) {
                return;
            }

            currentPath = parentPath;
        }
    }

    private async findContainingGitRepoRoot(targetPath: string): Promise<string | null> {
        const gitSearchPath = await this.resolveGitSearchPath(targetPath);
        const cachedGitRepoRoot = this.gitRepoRootCache.get(gitSearchPath);
        if (cachedGitRepoRoot !== undefined) {
            return cachedGitRepoRoot;
        }

        try {
            const gitRepoRoot = (await simpleGit(gitSearchPath).raw([GIT_REPO_ROOT_COMMAND, GIT_REPO_ROOT_FLAG])).trim() || null;
            this.gitRepoRootCache.set(gitSearchPath, gitRepoRoot);
            return gitRepoRoot;
        } catch {
            this.gitRepoRootCache.set(gitSearchPath, null);
            return null;
        }
    }

    private async resolveGitSearchPath(targetPath: string): Promise<string> {
        const normalizedPath = path.resolve(targetPath);

        try {
            const targetStat = await fs.stat(normalizedPath);
            return targetStat.isDirectory() ? normalizedPath : path.dirname(normalizedPath);
        } catch {
            return path.dirname(normalizedPath);
        }
    }

    private async isGitRepoRoot(targetPath: string): Promise<boolean> {
        const normalizedPath = path.resolve(targetPath);
        const cachedValue = this.gitRepositoryDirectoryCache.get(normalizedPath);
        if (cachedValue !== undefined) {
            return cachedValue;
        }

        const hasGitDirectory = await fs.pathExists(path.join(normalizedPath, GIT_DIRECTORY_NAME));
        this.gitRepositoryDirectoryCache.set(normalizedPath, hasGitDirectory);
        return hasGitDirectory;
    }
}
