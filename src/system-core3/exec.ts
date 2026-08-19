export interface ExecOptions {
	cwd?: string;
	env?: Record<string, string>;
	timeout?: number;
	signal?: AbortSignal;
}

export interface ExecResult {
	stdout: string;
	stderr: string;
	code: number;
}

export async function execCommand(
	_command: string,
	_args: string[],
	_cwd?: string,
	_options?: ExecOptions,
): Promise<ExecResult> {
	return { stdout: "", stderr: "", code: 0 };
}
