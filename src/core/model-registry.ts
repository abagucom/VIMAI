import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import * as os from "node:os";
import { AuthStatus, AuthStorage } from "./auth-storage.js";

export interface Model {
    id: string;
    provider: string;
    name?: string;
    baseUrl?: string;
    contextWindow?: number;
    maxTokens?: number;
    headers?: Record<string, string>;
}

interface ProviderConfig {
    name?: string;
    baseUrl?: string;
    apiKey?: string;
    headers?: Record<string, string>;
    authHeader?: boolean;
    models?: Model[];
}

interface ModelsConfig {
    providers: Record<string, ProviderConfig>;
}

export type ResolvedRequestAuth =
    | {
            ok: true;
            apiKey?: string;
            headers?: Record<string, string>;
      }
    | {
            ok: false;
            error: string;
      };

function getAgentDir(): string {
    return join(os.homedir(), '.vimai');
}

export class ModelRegistry {
    private models: Model[] = [];
    private providerRequestConfigs: Map<string, Omit<ProviderConfig, 'models'>> = new Map();
    private loadError: string | undefined = undefined;
    readonly authStorage: AuthStorage;
    private modelsJsonPath: string | undefined;

    private constructor(authStorage: AuthStorage, modelsJsonPath: string | undefined) {
        this.authStorage = authStorage;
        this.modelsJsonPath = modelsJsonPath;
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
        this.loadError = undefined;
        this.loadModels();
    }

    getError(): string | undefined {
        return this.loadError;
    }

    private loadModels(): void {
        this.models = [];
        
        // Default built-in Ollama provider
        this.providerRequestConfigs.set('ollama', {
            name: 'Ollama (Local)',
            baseUrl: 'http://127.0.1.1:11434' // Fallback if missing
        });

        if (!this.modelsJsonPath || !existsSync(this.modelsJsonPath)) {
            return;
        }

        try {
            const content = readFileSync(this.modelsJsonPath, "utf-8");
            // Strip comments (simple regex for basic // comments)
            const cleaned = content.replace(/\/\/[^\n]*/g, "");
            const config = JSON.parse(cleaned) as ModelsConfig;

            if (config.providers) {
                for (const [providerName, providerConfig] of Object.entries(config.providers)) {
                    this.providerRequestConfigs.set(providerName, {
                        name: providerConfig.name,
                        baseUrl: providerConfig.baseUrl,
                        apiKey: providerConfig.apiKey,
                        headers: providerConfig.headers,
                        authHeader: providerConfig.authHeader
                    });

                    if (providerConfig.models && Array.isArray(providerConfig.models)) {
                        for (const modelDef of providerConfig.models) {
                            if (!modelDef.id) continue;
                            this.models.push({
                                id: modelDef.id,
                                provider: providerName,
                                name: modelDef.name ?? modelDef.id,
                                baseUrl: modelDef.baseUrl ?? providerConfig.baseUrl,
                                contextWindow: modelDef.contextWindow ?? 128000,
                                maxTokens: modelDef.maxTokens ?? 16384,
                                headers: modelDef.headers
                            });
                        }
                    }
                }
            }
        } catch (error) {
            this.loadError = `Failed to load models.json: ${error instanceof Error ? error.message : String(error)}`;
        }
    }

    getAll(): Model[] {
        return this.models;
    }

    getAvailable(): Model[] {
        return this.models.filter((m) => this.hasConfiguredAuth(m));
    }

    find(provider: string, modelId: string): Model | undefined {
        return this.models.find((m) => m.provider === provider && m.id === modelId);
    }

    hasConfiguredAuth(model: Model): boolean {
        // ollama typically doesn't need auth, so if provider is ollama it's available
        if (model.provider === 'ollama') return true;
        
        return (
            this.authStorage.hasAuth(model.provider) ||
            this.providerRequestConfigs.get(model.provider)?.apiKey !== undefined
        );
    }

    async getApiKeyAndHeaders(model: Model): Promise<ResolvedRequestAuth> {
        try {
            const providerConfig = this.providerRequestConfigs.get(model.provider);
            const apiKeyFromAuthStorage = await this.authStorage.getApiKey(model.provider, { includeFallback: false });
            
            // In VIMAI we don't have resolveConfigValue yet, so we just use the raw key string
            const apiKey = apiKeyFromAuthStorage ?? providerConfig?.apiKey;

            const providerHeaders = providerConfig?.headers;
            let headers = model.headers || providerHeaders
                    ? { ...model.headers, ...providerHeaders }
                    : undefined;

            if (providerConfig?.authHeader) {
                if (!apiKey) {
                    return { ok: false, error: `No API key found for "${model.provider}"` };
                }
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
        if (authStatus.source) {
            return authStatus;
        }

        const providerApiKey = this.providerRequestConfigs.get(provider)?.apiKey;
        if (!providerApiKey) {
            return authStatus;
        }

        if (process.env[providerApiKey]) {
            return { configured: true, source: "environment", label: providerApiKey };
        }

        return { configured: true, source: "models_json_key" };
    }
    
    getProviderConfig(provider: string) {
        return this.providerRequestConfigs.get(provider);
    }
}
