import type { ExtensionRunner, SessionShutdownEvent } from "../plugins-tool-view/index.js";
import { emitSessionShutdownEvent } from "../plugins-runner-core/runner.js";
import { pluginLog } from "../plugins-tool-read/plugins.ts";
import { assertSessionCwdExists, MissingSessionCwdError } from "../session-pty/session-cwd.js";
import { SessionManager } from "../session-storage-io/session-manager.js";

export async function emitBeforeSwitch(
	runner: ExtensionRunner,
	reason: "new" | "resume",
	targetSessionFile?: string,
): Promise<{ cancelled: boolean }> {
	if (!runner?.hasHandlers || !runner.hasHandlers("session_before_switch")) {
		return { cancelled: false };
	}

	const result = await runner.emit({
		type: "session_before_switch",
		reason,
		targetSessionFile,
	});
	return { cancelled: result?.cancel === true };
}

export async function emitBeforeFork(
	runner: ExtensionRunner,
	entryId: string,
	options: { position: "before" | "at" },
): Promise<{ cancelled: boolean }> {
	if (!runner?.hasHandlers || !runner.hasHandlers("session_before_fork")) {
		return { cancelled: false };
	}

	const result = await runner.emit({
		type: "session_before_fork",
		entryId,
		...options,
	});
	return { cancelled: result?.cancel === true };
}

export async function teardownCurrentSession(
	runner: ExtensionRunner,
	beforeSessionInvalidate: (() => void) | undefined,
	disposeSession: () => void,
	reason: SessionShutdownEvent["reason"],
	targetSessionFile?: string,
): Promise<void> {
	await (emitSessionShutdownEvent as any)(runner, {
		type: "session_shutdown",
		reason,
		targetSessionFile,
	});
	beforeSessionInvalidate?.();
	disposeSession();
}

export function createSessionManagerForRuntime(cwd: string): SessionManager {
	let sessionManager = SessionManager.continueRecent(cwd);
	try {
		(assertSessionCwdExists as any)(cwd);
	} catch (error: any) {
		if (error instanceof (MissingSessionCwdError as any)) {
			pluginLog("session", error.message);
			sessionManager = SessionManager.create(cwd);
		} else {
			throw error;
		}
	}
	return sessionManager;
}
