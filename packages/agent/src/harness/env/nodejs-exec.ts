import { spawn } from "node:child_process";
import { err, ExecutionError, type Result, toError } from "../types.ts";
import { resolvePath } from "./nodejs-fs-helpers.ts";
import { getShellConfig, getShellEnv, killProcessTree } from "./nodejs-process-helpers.ts";

export async function execCommand(
	cwdEnv: string,
	shellPath: string | undefined,
	shellEnv: NodeJS.ProcessEnv | undefined,
	command: string,
	options?: {
		cwd?: string;
		env?: Record<string, string>;
		timeout?: number;
		abortSignal?: AbortSignal;
		onStdout?: (chunk: string) => void;
		onStderr?: (chunk: string) => void;
	},
): Promise<Result<{ stdout: string; stderr: string; exitCode: number }, ExecutionError>> {
	if (options?.abortSignal?.aborted) return err(new ExecutionError("aborted", "aborted"));

	const cwd = options?.cwd ? resolvePath(cwdEnv, options.cwd) : cwdEnv;
	const shellConfig = await getShellConfig(shellPath);
	if (!shellConfig.ok) return shellConfig;

	return await new Promise((resolvePromise) => {
		let stdout = "";
		let stderr = "";
		let settled = false;
		let timedOut = false;
		let callbackError: ExecutionError | undefined;
		let child: ReturnType<typeof spawn> | undefined;
		let timeoutId: ReturnType<typeof setTimeout> | undefined;

		const onAbort = () => {
			if (child?.pid) {
				killProcessTree(child.pid);
			}
		};

		const settle = (result: Result<{ stdout: string; stderr: string; exitCode: number }, ExecutionError>) => {
			if (timeoutId) clearTimeout(timeoutId);
			if (options?.abortSignal) options.abortSignal.removeEventListener("abort", onAbort);
			if (settled) return;
			settled = true;
			resolvePromise(result);
		};

		try {
			child = spawn(shellConfig.value.shell, [...shellConfig.value.args, command], {
				cwd,
				detached: process.platform !== "win32",
				env: getShellEnv(shellEnv, options?.env),
				stdio: ["ignore", "pipe", "pipe"],
				windowsHide: true,
			});
		} catch (error) {
			const cause = toError(error);
			settle(err(new ExecutionError("spawn_error", cause.message, cause)));
			return;
		}

		timeoutId =
			typeof options?.timeout === "number"
				? setTimeout(() => {
						timedOut = true;
						if (child?.pid) {
							killProcessTree(child.pid);
						}
					}, options.timeout * 1000)
				: undefined;

		if (options?.abortSignal) {
			if (options.abortSignal.aborted) {
				onAbort();
			} else {
				options.abortSignal.addEventListener("abort", onAbort, { once: true });
			}
		}

		child.stdout?.setEncoding("utf8");
		child.stderr?.setEncoding("utf8");
		child.stdout?.on("data", (chunk: string) => {
			stdout += chunk;
			try {
				options?.onStdout?.(chunk);
			} catch (error) {
				const cause = toError(error);
				callbackError = new ExecutionError("callback_error", cause.message, cause);
				onAbort();
			}
		});
		child.stderr?.on("data", (chunk: string) => {
			stderr += chunk;
			try {
				options?.onStderr?.(chunk);
			} catch (error) {
				const cause = toError(error);
				callbackError = new ExecutionError("callback_error", cause.message, cause);
				onAbort();
			}
		});
		child.on("error", (error) => {
			const cause = toError(error);
			settle(err(new ExecutionError("spawn_error", cause.message, cause)));
		});
		child.on("close", (code) => {
			if (callbackError) {
				settle(err(callbackError));
			} else if (timedOut) {
				settle(err(new ExecutionError("timeout", `Command timed out after ${options?.timeout} seconds`)));
			} else if (options?.abortSignal?.aborted) {
				settle(err(new ExecutionError("aborted", "Command was aborted")));
			} else {
				settle(ok({ stdout, stderr, exitCode: code ?? 1 }));
			}
		});
	});
}
