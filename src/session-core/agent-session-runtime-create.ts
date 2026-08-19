import type { SessionStartEvent } from "../plugins-tool-view/index.js";
import { assertSessionCwdExists } from "../session-pty/session-cwd.js";
import type { SessionManager } from "../session-storage-io/session-manager.js";
import type {
	AgentSessionRuntime,
	CreateAgentSessionRuntimeFactory,
} from "./agent-session-runtime.js";

export async function createAgentSessionRuntime(
	createRuntime: CreateAgentSessionRuntimeFactory,
	options: {
		cwd: string;
		agentDir: string;
		sessionManager: SessionManager;
		sessionStartEvent?: SessionStartEvent;
	},
): Promise<AgentSessionRuntime> {
	(assertSessionCwdExists as any)(options.cwd);
	const result: any = await createRuntime(options);
	return new (result.session?.constructor || (result as any).constructor)({
		session: result.session,
		services: result.services,
		createRuntime,
		diagnostics: result.diagnostics,
		modelFallbackMessage: result.modelFallbackMessage,
	});
}
