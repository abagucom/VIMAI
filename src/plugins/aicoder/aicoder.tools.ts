import { exec } from 'child_process';
import { promisify } from 'util';

const execAsync = promisify(exec);

export const TOOL_RUN_LINUX = 'run_linux';
export const TOOL_FETCH_WEBPAGE = 'fetch_webpage';

export const TOOL_DEFINITIONS = [
    {
        type: 'function',
        function: {
            name: TOOL_RUN_LINUX,
            description: 'Run a Linux shell command in the workspace directory.',
            parameters: {
                type: 'object',
                properties: {
                    command: {
                        type: 'string',
                        description: 'The full shell command to execute.'
                    }
                },
                required: ['command']
            }
        }
    },
    {
        type: 'function',
        function: {
            name: TOOL_FETCH_WEBPAGE,
            description: 'Fetch the content of a web page.',
            parameters: {
                type: 'object',
                properties: {
                    url: {
                        type: 'string',
                        description: 'The URL to fetch.'
                    }
                },
                required: ['url']
            }
        }
    }
];

export class ToolExecutor {
    static async execute(cwd: string, toolCall: { name: string; arguments: any }): Promise<string> {
        const { name, arguments: args } = toolCall;

        switch (name) {
            case TOOL_RUN_LINUX:
                return this.runCommand(cwd, args.command);
            case TOOL_FETCH_WEBPAGE:
                return this.fetchWebpage(args.url);
            default:
                return JSON.stringify({ error: `Unsupported tool: ${name}` });
        }
    }

    private static async runCommand(cwd: string, command: string): Promise<string> {
        try {
            const { stdout, stderr } = await execAsync(command, { cwd });
            return JSON.stringify({
                command,
                stdout,
                stderr,
                exit_code: 0
            });
        } catch (error: any) {
            return JSON.stringify({
                command,
                stdout: error.stdout || '',
                stderr: error.stderr || error.message,
                exit_code: error.code || 1
            });
        }
    }

    private static async fetchWebpage(url: string): Promise<string> {
        try {
            const response = await fetch(url);
            const data = await response.text();
            return JSON.stringify({
                url,
                content: data
            });
        } catch (error: any) {
            return JSON.stringify({
                error: `Failed to fetch URL: ${error.message}`
            });
        }
    }
}
