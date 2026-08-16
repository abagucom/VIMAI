import * as fs from 'fs/promises';
import * as path from 'path';
import { glob } from 'glob';
import { minimatch } from 'minimatch';
import * as yaml from 'js-yaml';
import * as os from 'os';

export interface InstructionFile {
    relativePath: string;
    content: string;
}

interface Frontmatter {
    applyTo?: string[];
    excludeAgents?: string[];
}

export class InstructionService {
    private readonly AGENT_NAME = 'aicoder';

    async loadInstructions(cwd: string, contextPaths: string[]): Promise<string> {
        const roots = await this.collectInstructionRoots(cwd, contextPaths);
        const instructionFiles: InstructionFile[] = [];
        const seenPaths = new Set<string>();

        const agentFiles = await this.loadAgentFiles(cwd);
        for (const file of agentFiles) {
            if (!seenPaths.has(file.relativePath)) {
                instructionFiles.push(file);
                seenPaths.add(file.relativePath);
            }
        }

        const rootFiles = await Promise.all(roots.map(async root => {
            const [repoFile, pathFiles] = await Promise.all([
                this.loadRepoInstructions(root),
                this.loadPathInstructions(root, contextPaths),
            ]);

            return {
                repoFile,
                pathFiles,
            };
        }));

        for (const { repoFile, pathFiles } of rootFiles) {
            if (repoFile && !seenPaths.has(repoFile.relativePath)) {
                instructionFiles.push(repoFile);
                seenPaths.add(repoFile.relativePath);
            }

            for (const file of pathFiles) {
                if (!seenPaths.has(file.relativePath)) {
                    instructionFiles.push(file);
                    seenPaths.add(file.relativePath);
                }
            }
        }

        if (instructionFiles.length === 0) return '';

        let output = '### Copilot Instructions\n\n';
        for (const file of instructionFiles) {
            output += `File: ${file.relativePath}\n---\n${file.content}\n\n`;
        }
        return output;
    }

    async loadSystemPrompt(cwd: string, defaultPrompt: string): Promise<string> {
        let systemPrompt = defaultPrompt;

        // Discover SYSTEM.md
        const projectSysPath = path.join(cwd, '.vimai', 'SYSTEM.md');
        const globalSysPath = path.join(os.homedir(), '.vimai', 'agent', 'SYSTEM.md');

        try {
            const stats = await fs.stat(projectSysPath);
            if (stats.isFile()) {
                systemPrompt = (await fs.readFile(projectSysPath, 'utf-8')).trim();
            }
        } catch {
            try {
                const stats = await fs.stat(globalSysPath);
                if (stats.isFile()) {
                    systemPrompt = (await fs.readFile(globalSysPath, 'utf-8')).trim();
                }
            } catch {}
        }

        // Discover APPEND_SYSTEM.md
        const projectAppPath = path.join(cwd, '.vimai', 'APPEND_SYSTEM.md');
        const globalAppPath = path.join(os.homedir(), '.vimai', 'agent', 'APPEND_SYSTEM.md');
        let appendPrompt = '';

        try {
            const stats = await fs.stat(projectAppPath);
            if (stats.isFile()) {
                appendPrompt = (await fs.readFile(projectAppPath, 'utf-8')).trim();
            }
        } catch {
            try {
                const stats = await fs.stat(globalAppPath);
                if (stats.isFile()) {
                    appendPrompt = (await fs.readFile(globalAppPath, 'utf-8')).trim();
                }
            } catch {}
        }

        if (appendPrompt) {
            systemPrompt += '\n\n' + appendPrompt;
        }

        return systemPrompt;
    }

    private async loadAgentFiles(cwd: string): Promise<InstructionFile[]> {
        const files: InstructionFile[] = [];
        const seenPaths = new Set<string>();

        // 1. Global context (~/.vimai/agent)
        const agentDir = path.join(os.homedir(), '.vimai', 'agent');
        const globalCandidates = ['AGENTS.md', 'AGENTS.MD', 'CLAUDE.md', 'CLAUDE.MD'];
        for (const filename of globalCandidates) {
            const filePath = path.join(agentDir, filename);
            try {
                const stats = await fs.stat(filePath);
                if (stats.isFile()) {
                    const content = await fs.readFile(filePath, 'utf-8');
                    files.push({ relativePath: filePath, content: content.trim() });
                    seenPaths.add(filePath);
                    break;
                }
            } catch {
                // Ignore
            }
        }

        // 2. Ancestor context (cwd up to root)
        const ancestorFiles: InstructionFile[] = [];
        let currentDir = cwd;
        const rootDir = path.parse(cwd).root;

        while (true) {
            const candidates = ['AGENTS.md', 'AGENTS.MD', 'CLAUDE.md', 'CLAUDE.MD'];
            for (const filename of candidates) {
                const filePath = path.join(currentDir, filename);
                if (seenPaths.has(filePath)) continue;
                
                try {
                    const stats = await fs.stat(filePath);
                    if (stats.isFile()) {
                        const content = await fs.readFile(filePath, 'utf-8');
                        ancestorFiles.unshift({
                            relativePath: filePath,
                            content: content.trim()
                        });
                        seenPaths.add(filePath);
                        break; // Only pick one per directory (prefers AGENTS.md)
                    }
                } catch {
                    // Ignore if file doesn't exist
                }
            }

            if (currentDir === rootDir) break;
            const parentDir = path.dirname(currentDir);
            if (parentDir === currentDir) break;
            currentDir = parentDir;
        }

        files.push(...ancestorFiles);
        return files;
    }

    private async collectInstructionRoots(cwd: string, contextPaths: string[]): Promise<string[]> {
        const roots = new Set<string>();
        if (contextPaths.length === 0) {
            roots.add(await this.resolveInstructionRoot(cwd));
        } else {
            const fallbackRoot = await this.resolveInstructionRoot(cwd);
            const resolvedRoots = await Promise.all(contextPaths.map(async p => {
                const absolutePath = path.isAbsolute(p) ? p : path.join(cwd, p);
                try {
                    return await this.resolveInstructionRoot(absolutePath);
                } catch {
                    return fallbackRoot;
                }
            }));

            resolvedRoots.forEach(root => roots.add(root));
        }
        return Array.from(roots);
    }

    private async resolveInstructionRoot(startPath: string): Promise<string> {
        let current: string;
        try {
            const stats = await fs.stat(startPath);
            current = stats.isFile() ? path.dirname(startPath) : startPath;
        } catch {
            current = path.dirname(startPath);
        }

        while (current !== path.dirname(current)) {
            const githubPath = path.join(current, '.github');
            const gitPath = path.join(current, '.git');
            try {
                const [ghStats, gitStats] = await Promise.allSettled([
                    fs.stat(githubPath),
                    fs.stat(gitPath)
                ]);
                if ((ghStats.status === 'fulfilled' && ghStats.value.isDirectory()) ||
                    (gitStats.status === 'fulfilled' && gitStats.value.isDirectory())) {
                    return current;
                }
            } catch { }
            current = path.dirname(current);
        }
        return current;
    }

    private async loadRepoInstructions(root: string): Promise<InstructionFile | null> {
        const p = path.join(root, '.github', 'copilot-instructions.md');
        try {
            const content = await fs.readFile(p, 'utf-8');
            return { relativePath: path.relative(root, p), content: content.trim() };
        } catch {
            return null;
        }
    }

    private async loadPathInstructions(root: string, contextPaths: string[]): Promise<InstructionFile[]> {
        const promptsDir = path.join(root, '.github', 'prompts');
        try {
            const stats = await fs.stat(promptsDir);
            if (!stats.isDirectory()) return [];
        } catch {
            return [];
        }

        // Using glob v10/v11 API
        const files = await glob('**/*.prompt.md', { cwd: promptsDir, absolute: true });
        const matched = await Promise.all(files.map(async file => {
            try {
                const content = await fs.readFile(file, 'utf-8');
                const parsed = this.parsePromptFile(content);

                if (!parsed.body) {
                    return null;
                }

                if (parsed.frontmatter.excludeAgents?.includes(this.AGENT_NAME)) {
                    return null;
                }

                const patterns = parsed.frontmatter.applyTo || [];
                if (patterns.length > 0) {
                    const isMatch = contextPaths.some(cp => {
                        const relPath = path.relative(root, path.isAbsolute(cp) ? cp : path.join(root, cp));
                        return patterns.some(pattern => minimatch(relPath, pattern));
                    });
                    if (!isMatch) {
                        return null;
                    }
                }

                return {
                    relativePath: path.relative(root, file),
                    content: parsed.body,
                } satisfies InstructionFile;
            } catch (e) {
                console.error(`Error parsing instruction file ${file}:`, e);
                return null;
            }
        }));

        return matched.filter((file): file is InstructionFile => file !== null);
    }

    private parsePromptFile(content: string): { frontmatter: Frontmatter, body: string } {
        // Try to find frontmatter between --- and ---
        const fmRegex = /^---\r?\n([\s\S]*?)\n---\r?\n([\s\S]*)$/;
        const match = content.match(fmRegex);

        if (!match) {
            return { frontmatter: {}, body: content.trim() };
        }

        try {
            const fm = yaml.load(match[1]) as Frontmatter;
            return { frontmatter: fm || {}, body: match[2].trim() };
        } catch {
            return { frontmatter: {}, body: match[2].trim() };
        }
    }
}
