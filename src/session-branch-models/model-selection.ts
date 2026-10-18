import type { Model } from "@earendil-works/vimai-ai";
import { modelsAreEqual, streamSimple } from "@earendil-works/vimai-ai";
import type { ModelRegistry } from "../ai-models-registry/model-registry.js";
import type { SessionManager } from "../session-storage-io/session-manager.js";
import type { SettingsManager } from "../system-settings/settings-manager.js";
import type { ExtensionRunner, ThinkingLevel, Agent } from "../plugins-tool-view/index.js";
import { formatNoApiKeyFoundMessage } from "../system-core/auth-guidance.js";
import type { ModelCycleResult } from "../session-branch-types/types.js";

export interface ModelSelectionContext {
	agent: Agent;
	modelRegistry: ModelRegistry;
	sessionManager: SessionManager;
	settingsManager: SettingsManager;
	extensionRunner: ExtensionRunner;
	scopedModels: Array<{ model: Model<any>; thinkingLevel?: ThinkingLevel }>;
	getThinkingLevelForModelSwitch: (explicitLevel?: ThinkingLevel) => ThinkingLevel;
	setThinkingLevel: (level: ThinkingLevel) => void;
	getThinkingLevel: () => ThinkingLevel;
}

export async function getRequiredRequestAuth(
	modelRegistry: ModelRegistry,
	model: Model<any>,
): Promise<{ apiKey: string; headers?: Record<string, string> }> {
	const result = await modelRegistry.getApiKeyAndHeaders(model);
	if (!result.ok) {
		if (result.error.startsWith("No API key found")) {
			throw new Error(formatNoApiKeyFoundMessage(model.provider));
		}
		throw new Error(result.error);
	}
	if (result.apiKey) {
		return { apiKey: result.apiKey, headers: result.headers };
	}

	const isOAuth = modelRegistry.isUsingOAuth(model);
	if (isOAuth) {
		throw new Error(
			`Authentication failed for "${model.provider}". ` +
				`Credentials may have expired or network is unavailable. ` +
				`Run '/login ${model.provider}' to re-authenticate.`,
		);
	}
	throw new Error(formatNoApiKeyFoundMessage(model.provider));
}

export async function getCompactionRequestAuth(
	modelRegistry: ModelRegistry,
	agent: Agent,
	model: Model<any>,
): Promise<{ apiKey?: string; headers?: Record<string, string> }> {
	if (agent.streamFn === streamSimple) {
		return getRequiredRequestAuth(modelRegistry, model);
	}
	const result = await modelRegistry.getApiKeyAndHeaders(model);
	return result.ok ? { apiKey: result.apiKey, headers: result.headers } : {};
}

export async function emitModelSelect(
	runner: ExtensionRunner,
	nextModel: Model<any>,
	previousModel: Model<any> | undefined,
	source: "set" | "cycle" | "restore",
): Promise<void> {
	if (modelsAreEqual(previousModel, nextModel)) return;
	await runner.emit({
		type: "model_select",
		model: nextModel,
		previousModel,
		source,
	});
}

export async function applySetModel(
	ctx: ModelSelectionContext,
	model: Model<any>,
): Promise<void> {
	if (!ctx.modelRegistry.hasConfiguredAuth(model)) {
		throw new Error(`No API key for ${model.provider}/${model.id}`);
	}

	const previousModel = ctx.agent.state.model;
	const thinkingLevel = ctx.getThinkingLevelForModelSwitch();
	ctx.agent.state.model = model;
	ctx.sessionManager.appendModelChange(model.provider, model.id);
	ctx.settingsManager.setDefaultModelAndProvider(model.provider, model.id);

	ctx.setThinkingLevel(thinkingLevel);
	await emitModelSelect(ctx.extensionRunner, model, previousModel, "set");
}

export async function cycleScopedModel(
	ctx: ModelSelectionContext,
	direction: "forward" | "backward",
): Promise<ModelCycleResult | undefined> {
	const scopedModels = ctx.scopedModels.filter((scoped) => ctx.modelRegistry.hasConfiguredAuth(scoped.model));
	if (scopedModels.length <= 1) return undefined;

	const currentModel = ctx.agent.state.model;
	let currentIndex = scopedModels.findIndex((sm) => modelsAreEqual(sm.model, currentModel));

	if (currentIndex === -1) currentIndex = 0;
	const len = scopedModels.length;
	const nextIndex = direction === "forward" ? (currentIndex + 1) % len : (currentIndex - 1 + len) % len;
	const next = scopedModels[nextIndex];
	const thinkingLevel = ctx.getThinkingLevelForModelSwitch(next.thinkingLevel);

	ctx.agent.state.model = next.model;
	ctx.sessionManager.appendModelChange(next.model.provider, next.model.id);
	ctx.settingsManager.setDefaultModelAndProvider(next.model.provider, next.model.id);

	ctx.setThinkingLevel(thinkingLevel);
	await emitModelSelect(ctx.extensionRunner, next.model, currentModel, "cycle");

	return { model: next.model, thinkingLevel: ctx.getThinkingLevel(), isScoped: true };
}

export async function cycleAvailableModel(
	ctx: ModelSelectionContext,
	direction: "forward" | "backward",
): Promise<ModelCycleResult | undefined> {
	const availableModels = await ctx.modelRegistry.getAvailable();
	if (availableModels.length <= 1) return undefined;

	const currentModel = ctx.agent.state.model;
	let currentIndex = availableModels.findIndex((m) => modelsAreEqual(m, currentModel));

	if (currentIndex === -1) currentIndex = 0;
	const len = availableModels.length;
	const nextIndex = direction === "forward" ? (currentIndex + 1) % len : (currentIndex - 1 + len) % len;
	const nextModel = availableModels[nextIndex];

	const thinkingLevel = ctx.getThinkingLevelForModelSwitch();
	ctx.agent.state.model = nextModel;
	ctx.sessionManager.appendModelChange(nextModel.provider, nextModel.id);
	ctx.settingsManager.setDefaultModelAndProvider(nextModel.provider, nextModel.id);

	ctx.setThinkingLevel(thinkingLevel);
	await emitModelSelect(ctx.extensionRunner, nextModel, currentModel, "cycle");

	return { model: nextModel, thinkingLevel: ctx.getThinkingLevel(), isScoped: false };
}

