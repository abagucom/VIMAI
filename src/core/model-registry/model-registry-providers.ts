import { registerApiProvider, type Api, type Model, type OAuthProviderInterface, type SimpleStreamOptions } from "@earendil-works/vimai-ai";
import { registerOAuthProvider } from "@earendil-works/vimai-ai/oauth";
import type { AuthStorage } from "../auth-storage/auth-storage.js";
import type { ProviderConfigInput } from "./model-registry-types.js";

export function validateProviderConfig(providerName: string, config: ProviderConfigInput): void {
	if (config.streamSimple && !config.api) {
		throw new Error(`Provider ${providerName}: "api" is required when registering streamSimple.`);
	}
	if (!config.models || config.models.length === 0) return;
	if (!config.baseUrl) {
		throw new Error(`Provider ${providerName}: "baseUrl" is required when defining models.`);
	}
	if (!config.apiKey && !config.oauth) {
		throw new Error(`Provider ${providerName}: "apiKey" or "oauth" is required when defining models.`);
	}

	for (const modelDef of config.models) {
		const api = modelDef.api || config.api;
		if (!api) {
			throw new Error(`Provider ${providerName}, model ${modelDef.id}: no "api" specified.`);
		}
	}
}

export function upsertRegisteredProvider(
	registeredProviders: Map<string, ProviderConfigInput>,
	providerName: string,
	config: ProviderConfigInput,
): void {
	const existing = registeredProviders.get(providerName);
	if (!existing) {
		registeredProviders.set(providerName, config);
		return;
	}
	for (const k of Object.keys(config) as (keyof ProviderConfigInput)[]) {
		if (config[k] !== undefined) {
			(existing as Record<string, unknown>)[k] = config[k];
		}
	}
}

export function applyProviderConfig(
	providerName: string,
	config: ProviderConfigInput,
	models: Model<Api>[],
	authStorage: AuthStorage,
	storeProviderRequestConfig: (providerName: string, config: { apiKey?: string; headers?: Record<string, string>; authHeader?: boolean }) => void,
	storeModelHeaders: (providerName: string, modelId: string, headers?: Record<string, string>) => void,
): Model<Api>[] {
	let updatedModels = [...models];

	if (config.oauth) {
		const oauthProvider = { ...config.oauth, id: providerName } as OAuthProviderInterface;
		registerOAuthProvider(oauthProvider);
	}

	if (config.streamSimple) {
		const streamSimple = config.streamSimple;
		registerApiProvider(
			{
				api: config.api!,
				stream: (model, context, options) => streamSimple(model, context, options as SimpleStreamOptions),
				streamSimple,
			},
			`provider:${providerName}`,
		);
	}

	storeProviderRequestConfig(providerName, config);

	if (config.models && config.models.length > 0) {
		updatedModels = updatedModels.filter((m) => m.provider !== providerName);
		for (const modelDef of config.models) {
			const api = modelDef.api || config.api;
			storeModelHeaders(providerName, modelDef.id, modelDef.headers);

			updatedModels.push({
				id: modelDef.id,
				name: modelDef.name,
				api: api as Api,
				provider: providerName,
				baseUrl: modelDef.baseUrl ?? config.baseUrl!,
				reasoning: modelDef.reasoning,
				thinkingLevelMap: modelDef.thinkingLevelMap,
				input: modelDef.input as ("text" | "image")[],
				cost: modelDef.cost,
				contextWindow: modelDef.contextWindow,
				maxTokens: modelDef.maxTokens,
				headers: undefined,
				compat: modelDef.compat,
			} as Model<Api>);
		}

		const modifyModels = config.oauth?.modifyModels;
		if (typeof modifyModels === "function") {
			const cred = authStorage.get(providerName);
			if ((cred as any)?.type === "oauth") {
				updatedModels = modifyModels(updatedModels, cred as any);
			}
		}
	} else if (config.baseUrl || config.headers) {
		updatedModels = updatedModels.map((m) => {
			if (m.provider !== providerName) return m;
			return {
				...m,
				baseUrl: config.baseUrl ?? m.baseUrl,
			};
		});
	}

	return updatedModels;
}
