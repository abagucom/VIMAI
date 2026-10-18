import type { Agent, ExtensionRunner, PromptTemplate } from "../plugins-tool-view/index.js";
import type { AssistantMessage, Model } from "@earendil-works/vimai-ai";
import { formatNoApiKeyFoundMessage, formatNoModelSelectedMessage } from "../system-core/auth-guidance.js";
import { loadPromptTemplates as expandPromptTemplate } from "../plugins-tool-view/index.js";
import type { ResourceLoader } from "../plugins-runner-events/resource-loader.js";
import type { ModelRegistry } from "../ai-models-registry/model-registry.js";
import type { PromptOptions } from "../session-branch-types/types.js";
import type { PromptQueue } from "./prompt-queue.js";
import { expandSkillCommand, tryExecuteExtensionCommand } from "./skill-executor.js";
import type { CompactionController, CompactionControllerContext } from "../session-branch-compaction/compaction-control.js";

export interface PromptDispatcherContext {
	agent: Agent;
	model: Model<any> | undefined;
	modelRegistry: ModelRegistry;
	resourceLoader: ResourceLoader;
	promptTemplates: ReadonlyArray<PromptTemplate>;
	extensionRunner: ExtensionRunner;
	queue: PromptQueue;
	baseSystemPrompt: string;
	compaction: CompactionController;
	getCompactionContext: () => CompactionControllerContext;
	handlePostAgentRun: () => Promise<boolean>;
	flushPendingBashMessages: () => void;
	emitQueueUpdate: () => void;
	runAgentPrompt: (messages: any[]) => Promise<void>;
}

export async function dispatchPrompt(
	ctx: PromptDispatcherContext,
	text: string,
	options?: PromptOptions,
): Promise<void> {
	const expand = options?.expandPromptTemplates ?? true;
	const preflight = options?.preflightResult;
	let messages: any[] | undefined;

	try {
		if (expand && text.startsWith("/") && (await tryExecuteExtensionCommand(ctx.extensionRunner, text))) {
			preflight?.(true);
			return;
		}

		let currentText = text;
		if (ctx.extensionRunner.hasHandlers("input")) {
			const r = await ctx.extensionRunner.emitInput(currentText, options?.source ?? "interactive");
			if (r.action === "handled") {
				preflight?.(true);
				return;
			}
			if (r.action === "transform") {
				currentText = r.text;
			}
		}

		let expanded = currentText;
		if (expand) {
			expanded = expandSkillCommand(ctx.resourceLoader, ctx.extensionRunner, expanded);
			expanded = (await (expandPromptTemplate as any)(expanded, [...ctx.promptTemplates])) as string;
		}

		if (ctx.agent.state.isStreaming) {
			if (!options?.streamingBehavior) {
				throw new Error("Agent is already processing. Specify streamingBehavior ('steer' or 'followUp') to queue the message.");
			}
			if (options.streamingBehavior === "followUp") {
				ctx.queue.queueFollowUp(ctx.agent, expanded, ctx.emitQueueUpdate);
			} else {
				ctx.queue.queueSteer(ctx.agent, expanded, ctx.emitQueueUpdate);
			}
			preflight?.(true);
			return;
		}

		ctx.flushPendingBashMessages();

		if (!ctx.model) {
			throw new Error(formatNoModelSelectedMessage());
		}
		if (!ctx.modelRegistry.hasConfiguredAuth(ctx.model)) {
			if (ctx.modelRegistry.isUsingOAuth(ctx.model)) {
				throw new Error(`Authentication failed for "${ctx.model.provider}". Run '/login ${ctx.model.provider}' to re-authenticate.`);
			}
			throw new Error(formatNoApiKeyFoundMessage(ctx.model.provider));
		}

		const lastAssistant = ctx.agent.state.messages.slice().reverse().find((m: any) => m.role === "assistant") as AssistantMessage | undefined;
		if (lastAssistant && (await ctx.compaction.checkCompaction(ctx.getCompactionContext(), lastAssistant, false))) {
			try {
				await ctx.agent.continue();
				while (await ctx.handlePostAgentRun()) {
					await ctx.agent.continue();
				}
			} finally {
				ctx.flushPendingBashMessages();
			}
		}

		messages = [
			{ role: "user", content: [{ type: "text", text: expanded }], timestamp: Date.now() },
			...ctx.queue.drainPendingNextTurnMessages(),
		];

		const beforeRes = await ctx.extensionRunner.emitBeforeAgentStart(expanded, ctx.baseSystemPrompt, {} as any);
		if (beforeRes?.messages) {
			for (const m of beforeRes.messages) {
				messages.push({
					role: "custom",
					customType: m.customType,
					content: m.content,
					display: m.display,
					details: m.details,
					timestamp: Date.now(),
				});
			}
		}
		ctx.agent.state.systemPrompt = beforeRes?.systemPrompt ?? ctx.baseSystemPrompt;
	} catch (e) {
		preflight?.(false);
		throw e;
	}

	if (!messages) return;
	preflight?.(true);
	await ctx.runAgentPrompt(messages);
}

export async function dispatchCustomMessage<T = unknown>(
	ctx: PromptDispatcherContext,
	sessionManager: any,
	emit: (event: any) => void,
	message: { customType: string; content: any; display?: any; details?: any },
	options?: { triggerTurn?: boolean; deliverAs?: "steer" | "followUp" | "nextTurn" },
): Promise<void> {
	const appMessage = { role: "custom" as const, customType: message.customType, content: message.content, display: message.display, details: message.details, timestamp: Date.now() };
	if (options?.deliverAs === "nextTurn") {
		ctx.queue.pushPendingNextTurnMessage(appMessage);
	} else if (ctx.agent.state.isStreaming) {
		if (options?.deliverAs === "followUp") ctx.agent.followUp(appMessage);
		else ctx.agent.steer(appMessage);
	} else if (options?.triggerTurn) {
		await ctx.runAgentPrompt([appMessage]);
	} else {
		ctx.agent.state.messages.push(appMessage);
		sessionManager.appendCustomMessageEntry(message.customType, message.content, message.display, message.details);
		emit({ type: "message_start", message: appMessage });
		emit({ type: "message_end", message: appMessage });
	}
}

export async function dispatchUserMessage(
	ctx: PromptDispatcherContext,
	content: string | any[],
	options?: { deliverAs?: "steer" | "followUp" },
): Promise<void> {
	const text = typeof content === "string" ? content : content.map((p: any) => p.text).join("\n");
	await dispatchPrompt(ctx, text, { expandPromptTemplates: false, streamingBehavior: options?.deliverAs, source: "extension" });
}
