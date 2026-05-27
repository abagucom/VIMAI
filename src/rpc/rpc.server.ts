import type {
	RpcCommand,
	RpcExtensionUIRequest,
	RpcExtensionUIResponse,
	RpcResponse as AgentRpcResponse,
} from '../modes/rpc/rpc-types.js';

export type RpcRequest = RpcCommand | RpcExtensionUIResponse;
export type RpcResponse = AgentRpcResponse | RpcExtensionUIRequest | Record<string, unknown>;

async function runRpcAgentMain(): Promise<void> {
	const { main } = await import('../main.js');
	await main(['--mode', 'rpc']);
}

/**
 * Headless background server that speaks the agent RPC protocol over stdin/stdout.
 */
export class RpcServer {
	constructor(private readonly cwd: string = process.cwd()) {}

	public start(): void {
		if (this.cwd !== process.cwd()) {
			process.chdir(this.cwd);
		}

		void runRpcAgentMain().catch((error: unknown) => {
			const message = error instanceof Error ? error.message : String(error);
			process.stderr.write(`${message}\n`);
			process.exitCode = 1;
		});
	}
}
