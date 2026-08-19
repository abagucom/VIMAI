import { exec } from "node:child_process";

export function executeShellPipeline(
	pipeline: string[],
	cwd: string,
	env?: Record<string, string>,
): Promise<{ exitCode: number; stdout: string; stderr: string }> {
	if (!pipeline || pipeline.length === 0) {
		return Promise.resolve({ exitCode: 0, stdout: "", stderr: "" });
	}
	const command = pipeline.join(" | ");
	return new Promise((resolve) => {
		exec(command, { cwd, env: { ...process.env, ...env } }, (error, stdout, stderr) => {
			resolve({
				exitCode: error ? (typeof error.code === "number" ? error.code : 1) : 0,
				stdout: stdout ? stdout.toString() : "",
				stderr: stderr ? stderr.toString() : "",
			});
		});
	});
}
