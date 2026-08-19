export function executeShellPipeline(pipeline: string[], cwd: string): Promise<{ exitCode: number; stdout: string; stderr: string }> {
	return Promise.resolve({ exitCode: 0, stdout: "", stderr: "" });
}
