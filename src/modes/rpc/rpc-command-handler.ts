import type { AgentSessionRuntime } from "../../core/agent-session/agent-session-runtime.js";
import type { AgentSession } from "../../core/agent-session/agent-session.js";
import type { RpcCommand, RpcResponse, RpcSessionState, RpcSlashCommand } from "./rpc-types.js";

export function createSuccessResponse<T extends RpcCommand["type"]>(
	id: string | undefined,
	command: T,
	data?: object | null,
): RpcResponse {
	if (data === undefined) {
		return { id, type: "response", command, success: true } as RpcResponse;
	}
	return { id, type: "response", command, success: true, data } as RpcResponse;
}

export function createErrorResponse(id: string | undefined, command: string, message: string): RpcResponse {
	return { id, type: "response", command, success: false, error: message };
}

export async function handleRpcCommand(
	command: RpcCommand,
	runtimeHost: AgentSessionRuntime,
	session: AgentSession,
	rebindSession: () => Promise<void>,
	output: (obj: object) => void,
): Promise<RpcResponse | undefined> {
	const id = command.id;
	const success = (cmd: RpcCommand["type"], data?: object | null) => createSuccessResponse(id, cmd, data);
	const error = (cmd: string, msg: string) => createErrorResponse(id, cmd, msg);

	switch (command.type) {
		case "prompt": {
			let preflightSucceeded = false;
			void session
				.prompt(command.message, {
					images: command.images,
					streamingBehavior: command.streamingBehavior,
					source: "rpc",
					preflightResult: (didSucceed) => {
						if (didSucceed) {
							preflightSucceeded = true;
							output(success("prompt"));
						}
					},
				})
				.catch((e) => {
					if (!preflightSucceeded) output(error("prompt", e.message));
				});
			return undefined;
		}

		case "steer":
			await session.steer(command.message, command.images);
			return success("steer");

		case "follow_up":
			await session.followUp(command.message, command.images);
			return success("follow_up");

		case "abort":
			await session.abort();
			return success("abort");

		case "new_session": {
			const options = command.parentSession ? { parentSession: command.parentSession } : undefined;
			const result = await runtimeHost.newSession(options);
			if (!result.cancelled) await rebindSession();
			return success("new_session", result);
		}

		case "get_state": {
			const state: RpcSessionState = {
				model: session.model,
				thinkingLevel: session.thinkingLevel,
				isStreaming: session.isStreaming,
				isCompacting: session.isCompacting,
				steeringMode: session.steeringMode,
				followUpMode: session.followUpMode,
				sessionFile: session.sessionFile,
				sessionId: session.sessionId,
				sessionName: session.sessionName,
				autoCompactionEnabled: session.autoCompactionEnabled,
				messageCount: session.messages.length,
				pendingMessageCount: session.pendingMessageCount,
			};
			return success("get_state", state);
		}

		case "set_model": {
			const models = await session.modelRegistry.getAvailable();
			const model = models.find((m) => m.provider === command.provider && m.id === command.modelId);
			if (!model) return error("set_model", `Model not found: ${command.provider}/${command.modelId}`);
			await session.setModel(model);
			return success("set_model", model);
		}

		case "cycle_model": {
			const result = await session.cycleModel();
			return success("cycle_model", result ?? null);
		}

		case "get_available_models": {
			const models = await session.modelRegistry.getAvailable();
			return success("get_available_models", { models });
		}

		case "set_thinking_level":
			session.setThinkingLevel(command.level);
			return success("set_thinking_level");

		case "cycle_thinking_level": {
			const level = session.cycleThinkingLevel();
			return success("cycle_thinking_level", level ? { level } : null);
		}

		case "set_steering_mode":
			session.setSteeringMode(command.mode);
			return success("set_steering_mode");

		case "set_follow_up_mode":
			session.setFollowUpMode(command.mode);
			return success("set_follow_up_mode");

		case "compact": {
			const result = await session.compact(command.customInstructions);
			return success("compact", result);
		}

		case "set_auto_compaction":
			session.setAutoCompactionEnabled(command.enabled);
			return success("set_auto_compaction");

		case "set_auto_retry":
			session.setAutoRetryEnabled(command.enabled);
			return success("set_auto_retry");

		case "abort_retry":
			session.abortRetry();
			return success("abort_retry");

		case "bash": {
			const result = await session.executeBash(command.command);
			return success("bash", result);
		}

		case "abort_bash":
			session.abortBash();
			return success("abort_bash");

		case "get_session_stats":
			return success("get_session_stats", session.getSessionStats());

		case "export_html": {
			const path = await session.exportToHtml(command.outputPath);
			return success("export_html", { path });
		}

		case "switch_session": {
			const result = await runtimeHost.switchSession(command.sessionPath);
			if (!result.cancelled) await rebindSession();
			return success("switch_session", result);
		}

		case "fork": {
			const result = await runtimeHost.fork(command.entryId);
			if (!result.cancelled) await rebindSession();
			return success("fork", { text: result.selectedText, cancelled: result.cancelled });
		}

		case "clone": {
			const leafId = session.sessionManager.getLeafId();
			if (!leafId) return error("clone", "Cannot clone session: no current entry selected");
			const result = await runtimeHost.fork(leafId, { position: "at" });
			if (!result.cancelled) await rebindSession();
			return success("clone", { cancelled: result.cancelled });
		}

		case "get_fork_messages":
			return success("get_fork_messages", { messages: session.getUserMessagesForForking() });

		case "get_last_assistant_text":
			return success("get_last_assistant_text", { text: session.getLastAssistantText() });

		case "set_session_name": {
			const name = command.name.trim();
			if (!name) return error("set_session_name", "Session name cannot be empty");
			session.setSessionName(name);
			return success("set_session_name");
		}

		case "get_messages":
			return success("get_messages", { messages: session.messages });

		case "get_commands": {
			const commands: RpcSlashCommand[] = [];

			for (const cmd of session.extensionRunner.getRegisteredCommands()) {
				commands.push({
					name: cmd.invocationName,
					description: cmd.description,
					source: "extension",
					sourceInfo: cmd.sourceInfo,
				});
			}

			for (const template of session.promptTemplates) {
				commands.push({
					name: template.name,
					description: template.description,
					source: "prompt",
					sourceInfo: template.sourceInfo,
				});
			}

			for (const skill of session.resourceLoader.getSkills().skills) {
				commands.push({
					name: `skill:${skill.name}`,
					description: skill.description,
					source: "skill",
					sourceInfo: skill.sourceInfo,
				});
			}

			return success("get_commands", { commands });
		}

		default: {
			const unknownCommand = command as { type: string };
			return error(unknownCommand.type, `Unknown command: ${unknownCommand.type}`);
		}
	}
}
