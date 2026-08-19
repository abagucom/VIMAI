export type InstallMethod = "npm" | "bun" | "git" | "unknown";
export type SelfUpdateCommand = string[];

export function detectInstallMethod(): InstallMethod {
	return "npm";
}

export function getSelfUpdateCommand(): SelfUpdateCommand {
	return ["npm", "install", "-g", "vimai-ts"];
}

export function getSelfUpdateUnavailableInstruction(): string {
	return "Self update is unavailable for this installation method.";
}

export function getUpdateInstruction(): string {
	return "Run npm install -g vimai-ts to update.";
}

export function isBunBinary(): boolean {
	return false;
}

export function isBunRuntime(): boolean {
	return false;
}
