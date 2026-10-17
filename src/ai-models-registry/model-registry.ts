import {
	getModels,
	getProviders,
	resetApiProviders,
	type Api,
	type KnownProvider,
	type Model,
} from "@earendil-works/vimai-ai";
import { resetOAuthProviders } from "@earendil-works/vimai-ai";
import { join } from "path";
import { getAgentDir } from '../app/app-entry/config.js';
import { normalizePath } from '../utils/fs/paths.ts';
import type { AuthStatus, AuthStorage } from '../system-core/auth-storage.js';
import { loadCustomModels } from "../ai-models-loader/model-registry-loader.js";
import { applyModelOverride, emptyCustomModelsResult, mergeCompat } from "../ai-models-loader/model-registry-overrides.js";
import { applyProviderConfig, upsertRegisteredProvider, validateProviderConfig } from "../ai-models-loader/model-registry-providers.js";
import type { ModelOverride } from "../ai-models-loader/model-registry-schemas.js";
import type { ProviderConfigInput, ProviderOverride, ProviderRequestConfig, ResolvedRequestAuth } from "../ai-models-loader/model-registry-types.js";
import { BUILT_IN_PROVIDER_DISPLAY_NAMES } from '../ai-skills/provider-display-names.js';
import {
	resolveConfigValueOrThrow,
	resolveConfigValueUncached,
	resolveHeadersOrThrow,
} from "../system-panes/resolve-config-value.js";

export * from "../ai-models-loader/model-registry-types.js";
export * from "../ai-models-loader/model-registry-schemas.js";

export class ModelRegistry {
	private models: Model<Api>[] = [];
	private providerRequestConfigs: Map<string, ProviderRequestConfig> = new Map();
	private modelRequestHeaders: Map<string, Record<string, string>> = new Map();
	private registeredProviders: Map<string, ProviderConfigInput> = new Map();
	private loadError: string | undefined = undefined;
	readonly authStorage: AuthStorage;
	private modelsJsonPath: string | undefined;

	private constructor(authStorage: AuthStorage, modelsJsonPath: string | undefined) {
		this.authStorage = authStorage;
		this.modelsJsonPath = modelsJsonPath ? normalizePath(modelsJsonPath) : undefined;
		this.loadModels();
	}

	static create(authStorage: AuthStorage, modelsJsonPath: string = join(getAgentDir(), "models.json")): ModelRegistry {
		return new ModelRegistry(authStorage, modelsJsonPath);
	}

	static inMemory(authStorage: AuthStorage): ModelRegistry {
		return new ModelRegistry(authStorage, undefined);
	}

	refresh(): void {
		this.providerRequestConfigs.clear();
		this.modelRequestHeaders.clear();
		this.loadError = undefined;

		resetApiProviders();
		resetOAuthProviders();

		this.loadModels();

		for (const [providerName, config] of this.registeredProviders.entries()) {
			this.applyProviderConfig(providerName, config);
		}
	}

	getError(): string | undefined {
		return this.loadError;
	}

	private loadModels(): void {
		const {
			models: customModels,
			overrides,
			modelOverrides,
			error,
		} = this.modelsJsonPath
			? loadCustomModels(
					this.modelsJsonPath,
					(pName: string, cfg: any) => this.storeProviderRequestConfig(pName, cfg),
					(pName: string, mId: string, hdrs?: Record<string, string>) => this.storeModelHeaders(pName, mId, hdrs),
				)
			: emptyCustomModelsResult();

		if (error) this.loadError = error;

		const builtInModels = this.loadBuiltInModels(overrides, modelOverrides);
		let combined = this.mergeCustomModels(builtInModels, customModels);

		for (const oauthProvider of (this.authStorage as any).getOAuthProviders()) {
			const cred = this.authStorage.get(oauthProvider.id);
			if ((cred as any)?.type === "oauth" && oauthProvider.modifyModels) {
				combined = oauthProvider.modifyModels(combined, cred);
			}
		}

		this.models = combined;
	}

	private loadBuiltInModels(
		overrides: Map<string, ProviderOverride>,
		modelOverrides: Map<string, Map<string, ModelOverride>>,
	): Model<Api>[] {
		return getProviders().flatMap((provider) => {
			const models = getModels(provider as KnownProvider) as Model<Api>[];
			const providerOverride = overrides.get(provider);
			const perModelOverrides = modelOverrides.get(provider);

			return models.map((m) => {
				let model = m;

				if (providerOverride) {
					model = {
						...model,
						baseUrl: providerOverride.baseUrl ?? model.baseUrl,
						compat: mergeCompat(model.compat, providerOverride.compat),
					};
				}

				const modelOverride = perModelOverrides?.get(m.id);
				if (modelOverride) {
					model = applyModelOverride(model, modelOverride);
				}

				return model;
			});
		});
	}

	private mergeCustomModels(builtInModels: Model<Api>[], customModels: Model<Api>[]): Model<Api>[] {
		const merged = [...builtInModels];
		for (const customModel of customModels) {
			const existingIndex = merged.findIndex((m) => m.provider === customModel.provider && m.id === customModel.id);
			if (existingIndex >= 0) {
				merged[existingIndex] = customModel;
			} else {
				merged.push(customModel);
			}
		}
		return merged;
	}

	getAll(): Model<Api>[] { return this.models; }
	getAvailable(): Model<Api>[] { return this.models.filter((m) => this.hasConfiguredAuth(m)); }
	find(provider: string, modelId: string): Model<Api> | undefined { return this.models.find((m) => m.provider === provider && m.id === modelId); }

	hasConfiguredAuth(model: Model<Api>): boolean {
		return (
			this.authStorage.hasAuth(model.provider) ||
			this.providerRequestConfigs.get(model.provider)?.apiKey !== undefined
		);
	}

	private getModelRequestKey(provider: string, modelId: string): string {
		return `${provider}:${modelId}`;
	}

	private storeProviderRequestConfig(
		providerName: string,
		config: {
			apiKey?: string;
			headers?: Record<string, string>;
			authHeader?: boolean;
		},
	): void {
		if (!config.apiKey && !config.headers && !config.authHeader) return;
		this.providerRequestConfigs.set(providerName, {
			apiKey: config.apiKey,
			headers: config.headers,
			authHeader: config.authHeader,
		});
	}

	private storeModelHeaders(providerName: string, modelId: string, headers?: Record<string, string>): void {
		const key = this.getModelRequestKey(providerName, modelId);
		if (!headers || Object.keys(headers).length === 0) {
			this.modelRequestHeaders.delete(key);
			return;
		}
		this.modelRequestHeaders.set(key, headers);
	}

	async getApiKeyAndHeaders(model: Model<Api>): Promise<ResolvedRequestAuth> {
		try {
			const providerConfig = this.providerRequestConfigs.get(model.provider);
			const apiKeyFromAuthStorage = await this.authStorage.getApiKey(model.provider, { includeFallback: false });
			const apiKey =
				apiKeyFromAuthStorage ??
				(providerConfig?.apiKey
					? resolveConfigValueOrThrow(providerConfig.apiKey, `API key for provider "${model.provider}"`)
					: undefined);

			const providerHeaders = resolveHeadersOrThrow(providerConfig?.headers, `provider "${model.provider}"`);
			const modelHeaders = resolveHeadersOrThrow(
				this.modelRequestHeaders.get(this.getModelRequestKey(model.provider, model.id)),
				`model "${model.provider}/${model.id}"`,
			);

			let headers =
				model.headers || providerHeaders || modelHeaders
					? { ...model.headers, ...providerHeaders, ...modelHeaders }
					: undefined;

			if (providerConfig?.authHeader) {
				if (!apiKey) return { ok: false, error: `No API key found for "${model.provider}"` };
				headers = { ...headers, Authorization: `Bearer ${apiKey}` };
			}

			return {
				ok: true,
				apiKey,
				headers: headers && Object.keys(headers).length > 0 ? headers : undefined,
			};
		} catch (error) {
			return {
				ok: false,
				error: error instanceof Error ? error.message : String(error),
			};
		}
	}

	getProviderAuthStatus(provider: string): AuthStatus {
		const authStatus = this.authStorage.getAuthStatus(provider);
		if (authStatus.source) return authStatus;

		const providerApiKey = this.providerRequestConfigs.get(provider)?.apiKey;
		if (!providerApiKey) return authStatus;

		if (providerApiKey.startsWith("!")) {
			return { configured: true, source: "models_json_command" as any };
		}
		if (process.env[providerApiKey]) {
			return { configured: true, source: "environment", label: providerApiKey };
		}
		return { configured: true, source: "models_json_key" };
	}

	getProviderDisplayName(provider: string): string {
		const registeredProvider = this.registeredProviders.get(provider);
		const oauthProvider = (this.authStorage as any).getOAuthProviders().find((p: any) => p.id === provider);

		return (
			registeredProvider?.name ??
			registeredProvider?.oauth?.name ??
			oauthProvider?.name ??
			BUILT_IN_PROVIDER_DISPLAY_NAMES[provider] ??
			provider
		);
	}

	getModel(provider: string, id: string): Model<Api> | undefined {
		return this.find(provider, id);
	}

	getAllModels(): Model<Api>[] {
		return this.getAvailable();
	}

	async getApiKeyForProvider(provider: string): Promise<string | undefined> {
		const apiKey = await this.authStorage.getApiKey(provider, { includeFallback: false });
		if (apiKey !== undefined) return apiKey;

		const providerApiKey = this.providerRequestConfigs.get(provider)?.apiKey;
		return providerApiKey ? resolveConfigValueUncached(providerApiKey, providerApiKey) : undefined;
	}

	isUsingOAuth(model: Model<Api>): boolean {
		const cred = this.authStorage.get(model.provider);
		return (cred as any)?.type === "oauth";
	}

	registerProvider(providerName: string, config: ProviderConfigInput): void {
		validateProviderConfig(providerName, config);
		this.applyProviderConfig(providerName, config);
		upsertRegisteredProvider(this.registeredProviders, providerName, config);
	}

	unregisterProvider(providerName: string): void {
		if (!this.registeredProviders.has(providerName)) return;
		this.registeredProviders.delete(providerName);
		this.refresh();
	}

	private applyProviderConfig(providerName: string, config: ProviderConfigInput): void {
		this.models = applyProviderConfig(
			providerName,
			config,
			this.models,
			this.authStorage,
			(pName, cfg) => this.storeProviderRequestConfig(pName, cfg),
			(pName, mId, hdrs) => this.storeModelHeaders(pName, mId, hdrs),
		);
	}
}
