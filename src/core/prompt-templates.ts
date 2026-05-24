import * as fs from 'fs';
import * as path from 'path';
import { parseFrontmatter } from '../utils/frontmatter.js';

export const VIMAI_CONFIG_DIR = '.vimai';

/**
 * Represents a prompt template loaded from a .md file.
 * Triggered via `/templateName` slash command in the composer.
 */
export interface PromptTemplate {
    /** The slash command name (filename without .md extension) */
    name: string;
    /** Short description shown in the autocomplete popup */
    description: string;
    /** Hint shown after the command name in the autocomplete popup */
    argumentHint?: string;
    /** The full markdown body content */
    content: string;
    /** Absolute path to the source file */
    filePath: string;
    /** Which scope loaded this template: 'user' | 'project' */
    scope: 'user' | 'project';
}

/**
 * Parse bash-style quoted arguments from a string.
 * e.g. `"hello world" foo` => ['hello world', 'foo']
 */
export function parseCommandArgs(argsString: string): string[] {
    const args: string[] = [];
    let current = '';
    let inQuote: string | null = null;

    for (let i = 0; i < argsString.length; i++) {
        const char = argsString[i];
        if (inQuote) {
            if (char === inQuote) {
                inQuote = null;
            } else {
                current += char;
            }
        } else if (char === '"' || char === "'") {
            inQuote = char;
        } else if (/\s/.test(char)) {
            if (current) {
                args.push(current);
                current = '';
            }
        } else {
            current += char;
        }
    }

    if (current) args.push(current);
    return args;
}

/**
 * Substitute $1, $2, $@, $ARGUMENTS, ${@:N}, ${@:N:L} placeholders in template content.
 */
export function substituteArgs(content: string, args: string[]): string {
    let result = content;

    // Replace positional $1, $2, ... first
    result = result.replace(/\$(\d+)/g, (_, num) => {
        const index = parseInt(num, 10) - 1;
        return args[index] ?? '';
    });

    // Replace ${@:start} or ${@:start:length}
    result = result.replace(/\$\{@:(\d+)(?::(\d+))?\}/g, (_, startStr, lengthStr) => {
        let start = parseInt(startStr, 10) - 1;
        if (start < 0) start = 0;
        if (lengthStr) {
            return args.slice(start, start + parseInt(lengthStr, 10)).join(' ');
        }
        return args.slice(start).join(' ');
    });

    const allArgs = args.join(' ');
    result = result.replace(/\$ARGUMENTS/g, allArgs);
    result = result.replace(/\$@/g, allArgs);

    return result;
}

function loadTemplateFromFile(filePath: string, scope: 'user' | 'project'): PromptTemplate | null {
    try {
        const rawContent = fs.readFileSync(filePath, 'utf-8');
        const { frontmatter, body } = parseFrontmatter<Record<string, string>>(rawContent);

        const name = path.basename(filePath).replace(/\.md$/, '');

        let description = frontmatter.description || '';
        if (!description) {
            const firstLine = body.split('\n').find(line => line.trim());
            if (firstLine) {
                description = firstLine.slice(0, 60);
                if (firstLine.length > 60) description += '...';
            }
        }

        return {
            name,
            description,
            ...(frontmatter['argument-hint'] && { argumentHint: frontmatter['argument-hint'] }),
            content: body,
            filePath,
            scope,
        };
    } catch {
        return null;
    }
}

function loadTemplatesFromDir(dir: string, scope: 'user' | 'project'): PromptTemplate[] {
    const templates: PromptTemplate[] = [];
    if (!fs.existsSync(dir)) return templates;

    try {
        const entries = fs.readdirSync(dir, { withFileTypes: true });
        for (const entry of entries) {
            const fullPath = path.join(dir, entry.name);

            let isFile = entry.isFile();
            if (entry.isSymbolicLink()) {
                try {
                    isFile = fs.statSync(fullPath).isFile();
                } catch {
                    continue;
                }
            }

            if (isFile && entry.name.endsWith('.md')) {
                const template = loadTemplateFromFile(fullPath, scope);
                if (template) templates.push(template);
            }
        }
    } catch {
        // ignore read failures
    }

    return templates;
}

export interface LoadPromptTemplatesOptions {
    /** Working directory for project-local templates */
    cwd: string;
    /** Additional explicit paths (files or dirs) to scan */
    extraPaths?: string[];
}

/**
 * Load all prompt templates from:
 * 1. Project-local: `<cwd>/.vimai/prompts/`
 * 2. Any extra explicit paths passed in (e.g. from package manager)
 *
 * Later entries win if names clash.
 */
export function loadPromptTemplates(options: LoadPromptTemplatesOptions): PromptTemplate[] {
    const projectPromptsDir = path.resolve(options.cwd, VIMAI_CONFIG_DIR, 'prompts');
    const seen = new Map<string, PromptTemplate>();

    // 1. Project-local prompts
    for (const tpl of loadTemplatesFromDir(projectPromptsDir, 'project')) {
        seen.set(tpl.name, tpl);
    }

    // 2. Extra explicit paths
    for (const rawPath of options.extraPaths ?? []) {
        const resolvedPath = path.resolve(options.cwd, rawPath);
        if (!fs.existsSync(resolvedPath)) continue;

        try {
            const stats = fs.statSync(resolvedPath);
            if (stats.isDirectory()) {
                for (const tpl of loadTemplatesFromDir(resolvedPath, 'project')) {
                    seen.set(tpl.name, tpl);
                }
            } else if (stats.isFile() && resolvedPath.endsWith('.md')) {
                const tpl = loadTemplateFromFile(resolvedPath, 'project');
                if (tpl) seen.set(tpl.name, tpl);
            }
        } catch {
            // ignore
        }
    }

    return Array.from(seen.values());
}

/**
 * If `text` starts with `/templateName [args...]` and matches a loaded template,
 * returns the expanded content. Otherwise returns the original text unchanged.
 */
export function expandPromptTemplate(text: string, templates: PromptTemplate[]): string {
    if (!text.startsWith('/')) return text;

    const match = text.match(/^\/([^\s]+)(?:\s+([\s\S]*))?$/);
    if (!match) return text;

    const templateName = match[1];
    const argsString = match[2] ?? '';

    const template = templates.find(t => t.name === templateName);
    if (template) {
        const args = parseCommandArgs(argsString);
        return substituteArgs(template.content, args);
    }

    return text;
}
