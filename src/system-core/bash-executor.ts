export interface BashResult {
	stdout: string;
	stderr: string;
	exitCode: number;
}

export async function executeBashWithOperations(_command: string, _options?: any): Promise<BashResult> {
	return { stdout: "", stderr: "", exitCode: 0 };
}
