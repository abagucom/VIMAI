import { spawnSync, type SpawnSyncOptions, type SpawnSyncReturns } from "child_process";

export function spawnProcessSync(command: string, args: string[], options?: SpawnSyncOptions): SpawnSyncReturns<string | Buffer> {
	return spawnSync(command, args, options);
}

export function waitForChildProcess(_child: any): Promise<any> { return Promise.resolve(); }
