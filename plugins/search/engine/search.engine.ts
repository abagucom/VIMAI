import * as fs from 'fs/promises';
import * as path from 'path';
import { SearchMatch } from '../core/search.types.js';

export interface SearchOptions {
    caseSensitive: boolean;
    wholeWord: boolean;
    maxResults: number;
    maxFileBytes: number;
    preserveCase?: boolean;
    targetFiles?: string[];
}

export class SearchEngine {
    private static SKIPPED_DIRS = ['.git', 'node_modules', 'target', 'dist', 'build', '.next'];

    static async search(cwd: string, query: string, options: SearchOptions): Promise<SearchMatch[]> {
        if (!query.trim()) return [];

        const regex = this.buildRegex(query, options);
        const files = await this.collectFiles(cwd);
        const matches: SearchMatch[] = [];

        for (const file of files) {
            const fileMatches = await this.searchInFile(cwd, file, regex, options);
            matches.push(...fileMatches);
            if (matches.length >= options.maxResults) break;
        }

        return matches.slice(0, options.maxResults);
    }

    private static buildRegex(query: string, options: SearchOptions): RegExp {
        const pattern = options.wholeWord ? `\\b${query}\\b` : query;
        return new RegExp(pattern, options.caseSensitive ? 'g' : 'gi');
    }

    private static async collectFiles(dir: string): Promise<string[]> {
        const files: string[] = [];
        const entries = await fs.readdir(dir, { withFileTypes: true });

        for (const entry of entries) {
            const fullPath = path.join(dir, entry.name);
            if (this.SKIPPED_DIRS.includes(entry.name)) continue;

            if (entry.isDirectory()) {
                files.push(...(await this.collectFiles(fullPath)));
            } else if (entry.isFile()) {
                files.push(fullPath);
            }
        }
        return files;
    }

    private static async searchInFile(cwd: string, fullPath: string, regex: RegExp, options: SearchOptions): Promise<SearchMatch[]> {
        try {
            const stats = await fs.stat(fullPath);
            if (stats.size > options.maxFileBytes) return [];

            const content = await fs.readFile(fullPath, 'utf-8');
            if (content.includes('\0')) return []; // Skip binary

            const matches: SearchMatch[] = [];
            const lines = content.split('\n');
            const relativePath = path.relative(cwd, fullPath);

            for (let i = 0; i < lines.length; i++) {
                const line = lines[i];
                if (regex.test(line)) {
                    matches.push({
                        path: fullPath,
                        relative_path: relativePath,
                        line_number: i + 1,
                        column: 1, // Simple approximation
                        preview: line.trim()
                    });
                    regex.lastIndex = 0; // Reset for next line
                }
            }
            return matches;
        } catch {
            return [];
        }
    }

    static async replace(cwd: string, query: string, replacement: string, options: SearchOptions): Promise<number> {
        const regex = this.buildRegex(query, options);
        const files = options.targetFiles && options.targetFiles.length > 0
            ? options.targetFiles
            : await this.collectFiles(cwd);
        let replacedCount = 0;

        for (const file of files) {
            try {
                const content = await fs.readFile(file, 'utf-8');
                const updated = content.replace(regex, (match: string) => this.applyReplacement(match, replacement, !!options.preserveCase));
                if (updated !== content) {
                    await fs.writeFile(file, updated);
                    replacedCount++;
                }
            } catch { }
        }
        return replacedCount;
    }

    private static applyReplacement(match: string, replacement: string, preserveCase: boolean): string {
        if (!preserveCase) {
            return replacement;
        }

        if (match === match.toUpperCase()) {
            return replacement.toUpperCase();
        }
        if (match === match.toLowerCase()) {
            return replacement.toLowerCase();
        }
        if (match[0] === match[0].toUpperCase() && match.slice(1) === match.slice(1).toLowerCase()) {
            return replacement.charAt(0).toUpperCase() + replacement.slice(1).toLowerCase();
        }

        return replacement;
    }
}
