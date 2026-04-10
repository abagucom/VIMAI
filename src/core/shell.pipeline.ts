import { execFile } from 'child_process';
import { promisify } from 'util';

const DEFAULT_SHELL = '/bin/sh';
const DEFAULT_SHELL_ARGS = ['-lc'];
const MAX_BUFFER_BYTES = 1024 * 1024 * 8;
const PIPE_SEPARATOR = ' | ';
const SHELL_SETUP_COMMAND = 'set -e';

const execFileAsync = promisify(execFile);

export interface ShellPipelineOptions {
    cwd: string;
    env?: Record<string, string>;
}

export function buildShellPipeline(commands: string[]): string {
    return commands
        .map(command => command.trim())
        .filter(Boolean)
        .join(PIPE_SEPARATOR);
}

export async function executeShellPipeline(commands: string[], options: ShellPipelineOptions): Promise<string> {
    const pipeline = buildShellPipeline(commands);
    if (!pipeline) {
        return '';
    }

    const { stdout } = await execFileAsync(DEFAULT_SHELL, [...DEFAULT_SHELL_ARGS, `${SHELL_SETUP_COMMAND}; ${pipeline}`], {
        cwd: options.cwd,
        env: { ...process.env, ...options.env },
        maxBuffer: MAX_BUFFER_BYTES,
    });

    return stdout;
}