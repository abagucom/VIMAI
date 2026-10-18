import fs from 'fs';
import path from 'path';

export const INIT_SCRIPT_NAME = 'init_script.sh';
export const INIT_SCRIPT_COMMAND_ID = 'init_script';
export const INIT_SCRIPT_COMMAND_LABEL = 'init_script.sh';

export const DEFAULT_INIT_SCRIPT_CONTENT = `#!/bin/bash
# ==============================================================================
# VIMAI Terminal Initialization Script (init_script.sh)
# ==============================================================================
# This script runs automatically whenever any terminal pane is opened or split.
# Environment variables from .env (e.g. {{VAR_NAME}}) are substituted automatically.
# When an interactive command (e.g. 'su - <user>' or 'sudo') prompts for a password,
# it is answered automatically using the matching {{ENV_VAR}} from your .env file.
#
# Example:
#   su - priti
#   {{PRITI_PASSWORD}}
#   cd Desktop/llama
#   ls -ltr
# ==============================================================================

# su - priti
# {{PRITI_PASSWORD}}
# cd Desktop/llama
# ls -ltr
`;

export function findInitScriptPath(workspaceRoot: string): string | null {
    if (!workspaceRoot) return null;
    const candidates = [
        path.join(workspaceRoot, INIT_SCRIPT_NAME),
        path.join(workspaceRoot, '.vimai', INIT_SCRIPT_NAME),
    ];
    for (const candidate of candidates) {
        if (fs.existsSync(candidate)) return candidate;
    }
    return null;
}

export function ensureInitScript(workspaceRoot: string): string {
    const targetPath = path.isAbsolute(workspaceRoot)
        ? path.join(workspaceRoot, INIT_SCRIPT_NAME)
        : path.resolve(process.cwd(), workspaceRoot, INIT_SCRIPT_NAME);

    if (!fs.existsSync(targetPath)) {
        const dir = path.dirname(targetPath);
        if (!fs.existsSync(dir)) {
            fs.mkdirSync(dir, { recursive: true });
        }
        fs.writeFileSync(targetPath, DEFAULT_INIT_SCRIPT_CONTENT, { encoding: 'utf8', mode: 0o755 });
    }
    return targetPath;
}

export function loadEnvFile(workspaceRoot: string): Record<string, string> {
    const env: Record<string, string> = {};
    const envCandidates = [
        path.join(workspaceRoot, '.env'),
        path.join(workspaceRoot, '.vimai', '.env'),
    ];

    for (const envPath of envCandidates) {
        if (!fs.existsSync(envPath)) continue;
        try {
            const content = fs.readFileSync(envPath, 'utf8');
            for (const rawLine of content.split('\n')) {
                const line = rawLine.trim();
                if (!line || line.startsWith('#')) continue;
                const cleanLine = line.startsWith('export ') ? line.slice(7).trim() : line;
                const eqIdx = cleanLine.indexOf('=');
                if (eqIdx <= 0) continue;
                const key = cleanLine.slice(0, eqIdx).trim();
                let val = cleanLine.slice(eqIdx + 1).trim();
                if ((val.startsWith('"') && val.endsWith('"')) || (val.startsWith("'") && val.endsWith("'"))) {
                    val = val.slice(1, -1);
                } else {
                    const hashIdx = val.indexOf(' #');
                    if (hashIdx !== -1) val = val.slice(0, hashIdx).trim();
                }
                env[key] = val;
            }
        } catch {}
    }

    return { ...(process.env as Record<string, string>), ...env };
}

export interface InitScriptStep {
    command: string;
    passwordVar?: string;
}

export function parseInitScriptLines(content: string): InitScriptStep[] {
    const rawLines = content.split('\n').map(l => l.trim()).filter(l => l && !l.startsWith('#'));
    const steps: InitScriptStep[] = [];

    for (const line of rawLines) {
        const placeholderMatch = line.match(/^\{\{([a-zA-Z0-9_]+)\}\}$/);
        if (placeholderMatch) {
            const varName = placeholderMatch[1];
            if (steps.length > 0) {
                steps[steps.length - 1].passwordVar = varName;
            } else {
                steps.push({ command: line, passwordVar: varName });
            }
        } else {
            const suMatch = line.match(/^su\s+(?:-\s+)?([a-zA-Z0-9_-]+)/);
            const sudoMatch = line.match(/^sudo(?:\s+-u\s+([a-zA-Z0-9_-]+))?/);
            const user = suMatch?.[1] || (sudoMatch && sudoMatch[1]);
            const isSuOrSudo = Boolean(suMatch || sudoMatch);
            const defaultPasswordVar = user ? `${user.toUpperCase().replace(/[^A-Z0-9]/g, '_')}_PASSWORD` : (isSuOrSudo ? 'PASSWORD' : undefined);
            steps.push({ command: line, ...(defaultPasswordVar ? { passwordVar: defaultPasswordVar } : {}) });
        }
    }

    return steps;
}

export function substituteEnvVars(text: string, env: Record<string, string>): string {
    return text.replace(/\{\{([a-zA-Z0-9_]+)\}\}/g, (_, key) => env[key] ?? process.env[key] ?? '');
}

export function isPasswordPrompt(data: string): boolean {
    const clean = data.replace(/\x1b\[[0-9;?]*[a-zA-Z]/g, '').trimEnd();
    return /(?:password|Password|PASSWORD)[^:\n]*:\s*$/i.test(clean) || /\[sudo\] password for [^:\n]*:\s*$/i.test(clean);
}

export function isShellPrompt(data: string): boolean {
    const clean = data.replace(/\x1b\[[0-9;?]*[a-zA-Z]/g, '').trimEnd();
    return /[#$%>]\s*$/.test(clean) || clean.endsWith('$') || clean.endsWith('#');
}

export interface WritablePty {
    write(data: string): void;
    onData(listener: (data: string) => void): any;
}

export function executeTerminalInitScript(pty: WritablePty, workspaceRoot: string): void {
    const scriptPath = findInitScriptPath(workspaceRoot);
    if (!scriptPath) return;

    let content = '';
    try {
        content = fs.readFileSync(scriptPath, 'utf8');
    } catch {
        return;
    }

    const steps = parseInitScriptLines(content);
    if (steps.length === 0) return;

    const env = loadEnvFile(workspaceRoot);
    let stepIndex = 0;
    let currentPasswordVar: string | undefined = undefined;
    let settleTimer: NodeJS.Timeout | null = null;
    let active = true;

    function cleanup() {
        active = false;
        if (settleTimer) {
            clearTimeout(settleTimer);
            settleTimer = null;
        }
    }

    function sendNext() {
        if (!active) return;
        if (stepIndex >= steps.length) {
            cleanup();
            return;
        }

        const step = steps[stepIndex++];
        currentPasswordVar = step.passwordVar;
        const expandedCommand = substituteEnvVars(step.command, env);
        pty.write(`${expandedCommand}\r`);
    }

    pty.onData((data: string) => {
        if (!active) return;

        if (isPasswordPrompt(data)) {
            const varName = currentPasswordVar || 'PASSWORD';
            const pass = env[varName] ?? env['PASSWORD'] ?? process.env[varName] ?? '';
            currentPasswordVar = undefined;
            pty.write(`${pass}\r`);
            return;
        }

        if (isShellPrompt(data)) {
            if (settleTimer) clearTimeout(settleTimer);
            settleTimer = setTimeout(sendNext, 80);
            return;
        }

        if (settleTimer) clearTimeout(settleTimer);
        settleTimer = setTimeout(sendNext, 300);
    });

    setTimeout(sendNext, 200);
}
