import { spawn } from 'child_process';
import { OutputAccumulator } from '../output-accumulator.js';
import { DEFAULT_MAX_BYTES, formatSize } from '../truncate.js';

export const BASH_TOOL_NAME = 'bash';

export const bashToolDefinition = {
    type: 'function',
    function: {
        name: BASH_TOOL_NAME,
        description: `Execute a bash command in the current working directory. Returns stdout and stderr. Output is truncated to last 2000 lines or 50KB. If truncated, full output is saved to a temp file. Optionally provide a timeout in seconds.`,
        parameters: {
            type: 'object',
            properties: {
                command: {
                    type: 'string',
                    description: 'The full bash command to execute.'
                },
                timeout: {
                    type: 'number',
                    description: 'Timeout in seconds (optional, no default timeout)'
                }
            },
            required: ['command']
        }
    }
};

export async function executeBash(cwd: string, command: string, timeout?: number): Promise<string> {
    const output = new OutputAccumulator({ tempFilePrefix: "vimai-bash" });
    
    return new Promise((resolve) => {
        const child = spawn(command, {
            cwd,
            shell: true,
            stdio: ["ignore", "pipe", "pipe"],
            detached: process.platform !== "win32",
            windowsHide: true,
        });

        let timedOut = false;
        let timeoutHandle: NodeJS.Timeout | undefined;

        if (timeout !== undefined && timeout > 0) {
            timeoutHandle = setTimeout(() => {
                timedOut = true;
                if (child.pid) {
                    try {
                        process.kill(-child.pid);
                    } catch {
                        child.kill();
                    }
                }
            }, timeout * 1000);
        }

        child.stdout?.on('data', (data: Buffer) => output.append(data));
        child.stderr?.on('data', (data: Buffer) => output.append(data));

        child.on('close', async (exitCode) => {
            if (timeoutHandle) clearTimeout(timeoutHandle);

            output.finish();
            const snapshot = output.snapshot({ persistIfTruncated: true });
            await output.closeTempFile();

            const truncation = snapshot.truncation;
            let text = snapshot.content || "(no output)";
            
            if (truncation.truncated) {
                const startLine = truncation.totalLines - truncation.outputLines + 1;
                const endLine = truncation.totalLines;
                if (truncation.lastLinePartial) {
                    const lastLineSize = formatSize(output.getLastLineBytes());
                    text += `\n\n[Showing last ${formatSize(truncation.outputBytes)} of line ${endLine} (line is ${lastLineSize}). Full output: ${snapshot.fullOutputPath}]`;
                } else if (truncation.truncatedBy === "lines") {
                    text += `\n\n[Showing lines ${startLine}-${endLine} of ${truncation.totalLines}. Full output: ${snapshot.fullOutputPath}]`;
                } else {
                    text += `\n\n[Showing lines ${startLine}-${endLine} of ${truncation.totalLines} (${formatSize(DEFAULT_MAX_BYTES)} limit). Full output: ${snapshot.fullOutputPath}]`;
                }
            }

            if (timedOut) {
                text += `\n\nCommand timed out after ${timeout} seconds`;
            }

            resolve(JSON.stringify({
                command,
                output: text,
                exit_code: timedOut ? 124 : (exitCode ?? 1)
            }));
        });

        child.on('error', async (error: any) => {
            if (timeoutHandle) clearTimeout(timeoutHandle);

            output.finish();
            const snapshot = output.snapshot({ persistIfTruncated: true });
            await output.closeTempFile();

            resolve(JSON.stringify({
                command,
                output: snapshot.content + `\n\nError: ${error.message}`,
                exit_code: error.code || 1
            }));
        });
    });
}
