import { MODELS } from "./models.generated.ts";
import { MODELS as FULL_MODELS } from "./models.full.generated.ts";
import type { Api, Model, ModelThinkingLevel } from "../types/types.ts";

const USE_FULL_MODEL_CATALOG = process.env.VIMAI_USE_FULL_MODEL_CATALOG === "1";
const ACTIVE_MODELS = USE_FULL_MODEL_CATALOG ? FULL_MODELS : MODELS;
type Catalog = typeof FULL_MODELS & typeof MODELS;

const modelRegistry: Map<string, Map<string, Model<Api>>> = new Map();

for (const [provider, models] of Object.entries(ACTIVE_MODELS)) {
	const providerModels = new Map<string, Model<Api>>();
	for (const [id, model] of Object.entries(models)) {
		providerModels.set(id, model as Model<Api>);
	}
	modelRegistry.set(provider, providerModels);
}

export type ModelApi<TProvider extends keyof Catalog, TModelId extends keyof Catalog[TProvider]> =
	Catalog[TProvider][TModelId] extends { api: infer TApi } ? TApi : never;

export function getModel<TProvider extends keyof Catalog, TModelId extends keyof Catalog[TProvider] & string>(
	provider: TProvider & string,
	id: TModelId,
): Model<ModelApi<TProvider, TModelId>> {
	const providerModels = modelRegistry.get(provider);
	if (!providerModels) {
		throw new Error(`Unknown provider: ${provider}`);
	}
	const model = providerModels.get(id);
	if (!model) {
		throw new Error(`Unknown model '${id}' for provider '${provider}'`);
	}
	return model as Model<ModelApi<TProvider, TModelId>>;
}

export function hasModel(provider: string, id: string): boolean {
	const providerModels = modelRegistry.get(provider);
	if (!providerModels) {
		return false;
	}
	return providerModels.has(id);
}

export function calculateCost(
	model: Model<Api>,
	usage: { inputTokens?: number; outputTokens?: number; cacheReadTokens?: number; cacheWriteTokens?: number },
): number {
	const inputCost = ((usage.inputTokens || 0) / 1_000_000) * model.cost.input;
	const outputCost = ((usage.outputTokens || 0) / 1_000_000) * model.cost.output;
	const cacheReadCost = ((usage.cacheReadTokens || 0) / 1_000_000) * model.cost.cacheRead;
	const cacheWriteCost = ((usage.cacheWriteTokens || 0) / 1_000_000) * model.cost.cacheWrite;
	return inputCost + outputCost + cacheReadCost + cacheWriteCost;
}

export function supportsThinking(model: Model<Api>): boolean {
	if (!model.reasoning) {
		return false;
	}
	if (!model.thinkingLevelMap) {
		return true;
	}
	return Object.values(model.thinkingLevelMap).some((value) => value !== null);
}

export function supportsThinkingLevel(model: Model<Api>, level: ModelThinkingLevel): boolean {
	if (!model.reasoning) {
		return level === "off";
	}
	if (level === "off") {
		return true;
	}
	if (!model.thinkingLevelMap) {
		return true;
	}
	return model.thinkingLevelMap[level] !== null && model.thinkingLevelMap[level] !== undefined;
}

export function clampThinkingLevel(model: Model<Api>, requested: ModelThinkingLevel): ModelThinkingLevel {
	if (!model.reasoning || requested === "off") {
		return "off";
	}
	if (!model.thinkingLevelMap) {
		return requested;
	}

	const fallbackOrder: ModelThinkingLevel[] = ["high", "medium", "low", "minimal", "off"];
	const requestedIndex = fallbackOrder.indexOf(requested);
	const searchOrder = requestedIndex >= 0 ? fallbackOrder.slice(requestedIndex) : fallbackOrder;

	for (const candidate of searchOrder) {
		if (supportsThinkingLevel(model, candidate)) {
			return candidate;
		}
	}
	return "off";
}

export function getThinkingLevelValue(model: Model<Api>, level: ModelThinkingLevel): string | undefined {
	if (level === "off" || !model.thinkingLevelMap) {
		return undefined;
	}
	const mapped = model.thinkingLevelMap[level];
	return mapped === null ? undefined : mapped;
}

export function getAllModels(): Model<Api>[] {
	const all: Model<Api>[] = [];
	for (const providerModels of modelRegistry.values()) {
		for (const model of providerModels.values()) {
			all.push(model);
		}
	}
	return all;
}
