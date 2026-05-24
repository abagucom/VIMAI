import * as readline from 'readline';

export interface RpcRequest {
    id: string | number;
    method: string;
    params?: any;
}

export interface RpcResponse {
    id: string | number;
    result?: any;
    error?: {
        code: number;
        message: string;
    };
}

/**
 * Headless background server that talks JSON-RPC over stdin/stdout.
 */
export class RpcServer {
    private rl: readline.Interface;

    constructor(private cwd: string = process.cwd()) {
        this.rl = readline.createInterface({
            input: process.stdin,
            output: process.stdout,
            terminal: false,
        });
    }

    public start() {
        this.rl.on('line', async (line) => {
            if (!line.trim()) return;

            try {
                const request: RpcRequest = JSON.parse(line);
                await this.handleRequest(request);
            } catch (error: any) {
                this.sendError(null, -32700, `Parse error: ${error.message}`);
            }
        });
    }

    private async handleRequest(request: RpcRequest) {
        if (!request.id || !request.method) {
            this.sendError(request.id || null, -32600, 'Invalid Request');
            return;
        }

        try {
            switch (request.method) {
                case 'ping':
                    this.sendResult(request.id, 'pong');
                    break;
                case 'getCwd':
                    this.sendResult(request.id, this.cwd);
                    break;
                case 'exit':
                    this.sendResult(request.id, 'bye');
                    process.exit(0);
                    break;
                default:
                    this.sendError(request.id, -32601, 'Method not found');
                    break;
            }
        } catch (error: any) {
            this.sendError(request.id, -32000, `Internal error: ${error.message}`);
        }
    }

    private sendResult(id: string | number, result: any) {
        const response: RpcResponse = { id, result };
        process.stdout.write(JSON.stringify(response) + '\n');
    }

    private sendError(id: string | number | null, code: number, message: string) {
        const response: RpcResponse = { id: id as any, error: { code, message } };
        process.stdout.write(JSON.stringify(response) + '\n');
    }
}
