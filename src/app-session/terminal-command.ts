export const SHELL_FALLBACK_PATTERNS = [
    /bash:\s(?:syntax error|command not found|exec:)/i,
    /(?:^|\r?\n)[^\r\n]*[@:][^\r\n]*[$#]\s*$/m,
];

export function outputLooksLikeShellFallback(output: string): boolean {
    return SHELL_FALLBACK_PATTERNS.some(pattern => pattern.test(output));
}

export function posixShellQuote(value: string): string {
    if (!value) {
        return "''";
    }

    return `'${value.replace(/'/g, `'\\''`)}'`;
}

export function windowsShellQuote(value: string): string {
    return `"${value.replace(/"/g, '""')}"`;
}

export function buildTerminalPaneCommand(command: string, cwd?: string): string {
    const trimmedCommand = command.trim();
    if (!trimmedCommand) {
        return '';
    }

    if (!cwd) {
        return trimmedCommand;
    }

    if (process.platform === 'win32') {
        return `cd /d ${windowsShellQuote(cwd)} && ${trimmedCommand}`;
    }

    return `cd ${posixShellQuote(cwd)} && ${trimmedCommand}`;
}

