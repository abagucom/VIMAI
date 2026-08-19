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
): Model<any> {
	const providerModels = modelRegistry.get(provider);
	if (!providerModels) {
		throw new Error(`Unknown provider: ${provider}`);
	}
	const model = providerModels.get(id);
	if (!model) {
		throw new Error(`Unknown model '${id}' for provider '${provider}'`);
	}
	return model as Model<any>;
}

export function hasModel(provider: string, id: string): boolean {
	const providerModels = modelRegistry.get(provider);
	if (!providerModels) {
		return false;
	}
	return providerModels.has(id);
}

export function getModels<TProvider extends keyof Catalog>(provider: TProvider & string): Model<Api>[] {
	const providerModels = modelRegistry.get(provider);
	if (!providerModels) {
		return [];
	}
	return Array.from(providerModels.values());
}

export function getProviders(): string[] {
	return Array.from(modelRegistry.keys());
}

export function supportsThinkingLevel(model: Model<Api>, level: ModelThinkingLevel): boolean {
	if (!model.reasoning) {
		return level === "off";
	}
	if (!model.thinkingLevelMap) {
		return true;
	}
	const mapped = model.thinkingLevelMap[level];
	return mapped !== undefined && mapped !== null;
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

export function getSupportedThinkingLevels(model: Model<any>): ModelThinkingLevel[] {
	if (!model.reasoning) return ["off"];
	if (!model.thinkingLevelMap) return ["off", "minimal", "low", "medium", "high", "xhigh"];
	const levels: ModelThinkingLevel[] = ["off"];
	for (const level of ["minimal", "low", "medium", "high", "xhigh"] as ModelThinkingLevel[]) {
		if (model.thinkingLevelMap[level] !== undefined && model.thinkingLevelMap[level] !== null) {
			levels.push(level);
		}
	}
	return levels;
}

export function modelsAreEqual(a: Model<any> | undefined, b: Model<any> | undefined): boolean {
	if (!a || !b) return a === b;
	return a.provider === b.provider && a.id === b.id;
}

export function calculateCost(model: any, usage: any): void {
	if (!model || !usage) return;
	const cost = model.cost || { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 };
	const inputCost = (usage.input || 0) * (cost.input || 0) / 1000000;
	const outputCost = (usage.output || 0) * (cost.output || 0) / 1000000;
	const cacheReadCost = (usage.cacheRead || 0) * (cost.cacheRead || 0) / 1000000;
	const cacheWriteCost = (usage.cacheWrite || 0) * (cost.cacheWrite || 0) / 1000000;
	usage.cost = {
		input: inputCost,
		output: outputCost,
		cacheRead: cacheReadCost,
		cacheWrite: cacheWriteCost,
		total: inputCost + outputCost + cacheReadCost + cacheWriteCost,
	};
}
