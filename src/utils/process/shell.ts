export function killTrackedDetachedChildren(): void {}
export function getShellConfig(_shellPath?: string): any { return { shell: "bash", args: ["-c"] }; }
export function getShellEnv(): any { return {}; }
export function killProcessTree(_pid: number): void {}
export function trackDetachedChildPid(_pid: number): void {}
export function untrackDetachedChildPid(_pid: number): void {}
export function sanitizeBinaryOutput(str: string): string { return str; }
