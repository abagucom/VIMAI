export function flushRawStdout(): void {}
export function takeOverStdout(): void {}
export function waitForRawStdoutBackpressure(): Promise<void> { return Promise.resolve(); }
export function writeRawStdout(_data: string | Buffer): void {}
