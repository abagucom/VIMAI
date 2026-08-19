import { getModels, getProviders, type Api, type KnownProvider, type Model } from "@earendil-works/vimai-ai";
import { existsSync, readFileSync } from "fs";
import { formatValidationPath, stripJsonComments, validateModelsConfig, type ModelOverride, type ModelsConfig } from "../ai-models-loader/model-registry-schemas.js";
import { emptyCustomModelsResult, mergeCompat } from "../ai-models-loader/model-registry-overrides.js";
import type { CustomModelsResult, ProviderOverride } from "../ai-models-loader/model-registry-types.js";

export function validateConfig(config: ModelsConfig): void {
	const builtInProviders = new Set<string>(getProviders());
	for (const [providerName, providerConfig] of Object.entries(config.providers)) {
		const isBuiltIn = builtInProviders.has(providerName);
		const hasProviderApi = !!providerConfig.api;
		const models = providerConfig.models ?? [];
		const hasModelOverrides = providerConfig.modelOverrides && Object.keys(providerConfig.modelOverrides).length > 0;

		if (models.length === 0) {
			if (!providerConfig.baseUrl && !providerConfig.headers && !providerConfig.compat && !hasModelOverrides) {
				throw new Error(`Provider ${providerName}: must specify "baseUrl", "headers", "compat", "modelOverrides", or "models".`);
			}
		} else if (!isBuiltIn) {
			if (!providerConfig.baseUrl) throw new Error(`Provider ${providerName}: "baseUrl" is required when defining custom models.`);
			if (!providerConfig.apiKey) throw new Error(`Provider ${providerName}: "apiKey" is required when defining custom models.`);
		}

		for (const modelDef of models) {
			const hasModelApi = !!modelDef.api;
			if (!hasProviderApi && !hasModelApi && !isBuiltIn) {
				throw new Error(`Provider ${providerName}, model ${modelDef.id}: no "api" specified. Set at provider or model level.`);
			}
			if (!modelDef.id) throw new Error(`Provider ${providerName}: model missing "id"`);
			if (modelDef.contextWindow !== undefined && modelDef.contextWindow <= 0) throw new Error(`Provider ${providerName}, model ${modelDef.id}: invalid contextWindow`);
			if (modelDef.maxTokens !== undefined && modelDef.maxTokens <= 0) throw new Error(`Provider ${providerName}, model ${modelDef.id}: invalid maxTokens`);
		}
	}
}

export function parseModels(
	config: ModelsConfig,
	storeModelHeaders: (providerName: string, modelId: string, headers?: Record<string, string>) => void,
): Model<Api>[] {
	const models: Model<Api>[] = [];
	const builtInProviders = new Set<string>(getProviders());
	const builtInDefaultsCache = new Map<string, { api: string; baseUrl: string }>();

	const getBuiltInDefaults = (providerName: string): { api: string; baseUrl: string } | undefined => {
		if (!builtInProviders.has(providerName)) return undefined;
		if (builtInDefaultsCache.has(providerName)) return builtInDefaultsCache.get(providerName);
		const builtIn = getModels(providerName as KnownProvider) as Model<Api>[];
		if (builtIn.length === 0) return undefined;
		const defaults = { api: builtIn[0].api, baseUrl: builtIn[0].baseUrl };
		builtInDefaultsCache.set(providerName, defaults);
		return defaults;
	};

	for (const [providerName, providerConfig] of Object.entries(config.providers)) {
		const modelDefs = providerConfig.models ?? [];
		if (modelDefs.length === 0) continue;

		const builtInDefaults = getBuiltInDefaults(providerName);
		for (const modelDef of modelDefs) {
			const api = modelDef.api ?? providerConfig.api ?? builtInDefaults?.api;
			if (!api) continue;
			const baseUrl = modelDef.baseUrl ?? providerConfig.baseUrl ?? builtInDefaults?.baseUrl;
			if (!baseUrl) continue;

			const compat = mergeCompat(providerConfig.compat, modelDef.compat);
			storeModelHeaders(providerName, modelDef.id, modelDef.headers);

			const defaultCost = { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 };
			models.push({
				id: modelDef.id,
				name: modelDef.name ?? modelDef.id,
				api: api as Api,
				provider: providerName,
				baseUrl,
				reasoning: modelDef.reasoning ?? false,
				thinkingLevelMap: modelDef.thinkingLevelMap,
				input: (modelDef.input ?? ["text"]) as ("text" | "image")[],
				cost: modelDef.cost ?? defaultCost,
				contextWindow: modelDef.contextWindow ?? 128000,
				maxTokens: modelDef.maxTokens ?? 16384,
				headers: undefined,
				compat,
			} as Model<Api>);
		}
	}
	return models;
}

export function loadCustomModels(
	modelsJsonPath: string,
	storeProviderRequestConfig: (providerName: string, config: { apiKey?: string; headers?: Record<string, string>; authHeader?: boolean }) => void,
	storeModelHeaders: (providerName: string, modelId: string, headers?: Record<string, string>) => void,
): CustomModelsResult {
	if (!existsSync(modelsJsonPath)) return emptyCustomModelsResult();

	try {
		const content = readFileSync(modelsJsonPath, "utf-8");
		const parsed = JSON.parse(stripJsonComments(content)) as unknown;

		if (!validateModelsConfig.Check(parsed)) {
			const errors = validateModelsConfig
				.Errors(parsed)
				.map((error) => `  - ${formatValidationPath(error)}: ${error.message}`)
				.join("\n") || "Unknown schema error";
			return emptyCustomModelsResult(`Invalid models.json schema:\n${errors}\n\nFile: ${modelsJsonPath}`);
		}

		const config = parsed as ModelsConfig;
		validateConfig(config);

		const overrides = new Map<string, ProviderOverride>();
		const modelOverrides = new Map<string, Map<string, ModelOverride>>();

		for (const [providerName, providerConfig] of Object.entries(config.providers)) {
			if (providerConfig.baseUrl || providerConfig.compat) {
				overrides.set(providerName, { baseUrl: providerConfig.baseUrl, compat: providerConfig.compat });
			}
			storeProviderRequestConfig(providerName, providerConfig);
			if (providerConfig.modelOverrides) {
				modelOverrides.set(providerName, new Map(Object.entries(providerConfig.modelOverrides)));
				for (const [modelId, modelOverride] of Object.entries(providerConfig.modelOverrides)) {
					storeModelHeaders(providerName, modelId, modelOverride.headers);
				}
			}
		}

		return { models: parseModels(config, storeModelHeaders), overrides, modelOverrides, error: undefined };
	} catch (error) {
		if (error instanceof SyntaxError) {
			return emptyCustomModelsResult(`Failed to parse models.json: ${error.message}\n\nFile: ${modelsJsonPath}`);
		}
		return emptyCustomModelsResult(`Failed to load models.json: ${error instanceof Error ? error.message : error}\n\nFile: ${modelsJsonPath}`);
	}
}
