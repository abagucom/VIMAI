import type { SessionStartEvent } from "../../packages/agent/src/index.js";
import { assertSessionCwdExists } from "../session-core6/session-cwd.js";
import type { SessionManager } from "../session-core8/session-manager.js";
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
	assertSessionCwdExists(options.sessionManager, options.cwd);
	const result = await createRuntime(options);
	return new (result.session.constructor as any)({
		session: result.session,
		services: result.services,
		createRuntime,
		diagnostics: result.diagnostics,
		modelFallbackMessage: result.modelFallbackMessage,
	});
}
