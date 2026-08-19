import { VimaiApp } from '../../app/app-entry/app.ts';
import type {
	RpcCommand,
	RpcExtensionUIRequest,
	RpcExtensionUIResponse,
	RpcResponse as AgentRpcResponse,
} from '../../rpc-more/rpc-types.ts';

export type RpcRequest = RpcCommand | RpcExtensionUIResponse;
export type RpcResponse = AgentRpcResponse | RpcExtensionUIRequest | Record<string, unknown>;

/**
 * Headless background server.
 */
export class RpcServer {
	constructor(private readonly cwd: string = process.cwd()) {}

	public start(): void {
		if (this.cwd !== process.cwd()) {
			process.chdir(this.cwd);
		}
		const app = new VimaiApp(this.cwd);
		app.run();
	}
}
