import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import * as os from "node:os";

export type ApiKeyCredential = {
    type: "api_key";
    key: string;
};

export type AuthCredential = ApiKeyCredential;
export type AuthStorageData = Record<string, AuthCredential>;

export type AuthStatus = {
    configured: boolean;
    source?: "stored" | "runtime" | "environment" | "fallback" | "models_json_key";
    label?: string;
};

function getAgentDir(): string {
    return join(os.homedir(), '.vimai');
}

export class AuthStorage {
    private data: AuthStorageData = {};
    private runtimeOverrides: Map<string, string> = new Map();
    private fallbackResolver?: (provider: string) => string | undefined;
    private loadError: Error | null = null;
    private authPath: string;

    private constructor(authPath: string) {
        this.authPath = authPath;
        this.reload();
    }

    static create(authPath?: string): AuthStorage {
        return new AuthStorage(authPath ?? join(getAgentDir(), "auth.json"));
    }

    static inMemory(data: AuthStorageData = {}): AuthStorage {
        const storage = new AuthStorage("");
        storage.data = { ...data };
        return storage;
    }

    private ensureFileExists(): void {
        if (!this.authPath) return;
        const dir = dirname(this.authPath);
        if (!existsSync(dir)) {
            mkdirSync(dir, { recursive: true, mode: 0o700 });
        }
        if (!existsSync(this.authPath)) {
            writeFileSync(this.authPath, "{}", "utf-8");
            chmodSync(this.authPath, 0o600);
        }
    }

    setRuntimeApiKey(provider: string, apiKey: string): void {
        this.runtimeOverrides.set(provider, apiKey);
    }

    removeRuntimeApiKey(provider: string): void {
        this.runtimeOverrides.delete(provider);
    }

    setFallbackResolver(resolver: (provider: string) => string | undefined): void {
        this.fallbackResolver = resolver;
    }

    reload(): void {
        if (!this.authPath) return;
        this.ensureFileExists();
        try {
            const content = readFileSync(this.authPath, "utf-8");
            this.data = JSON.parse(content) as AuthStorageData;
            this.loadError = null;
        } catch (error) {
            this.loadError = error as Error;
            this.data = {};
        }
    }

    private persist(): void {
        if (!this.authPath || this.loadError) return;
        try {
            writeFileSync(this.authPath, JSON.stringify(this.data, null, 2), "utf-8");
            chmodSync(this.authPath, 0o600);
        } catch (error) {
            // Silently fail on persist error
        }
    }

    get(provider: string): AuthCredential | undefined {
        return this.data[provider] ?? undefined;
    }

    set(provider: string, credential: AuthCredential): void {
        this.data[provider] = credential;
        this.persist();
    }

    remove(provider: string): void {
        delete this.data[provider];
        this.persist();
    }

    list(): string[] {
        return Object.keys(this.data);
    }

    has(provider: string): boolean {
        return provider in this.data;
    }

    hasAuth(provider: string): boolean {
        if (this.runtimeOverrides.has(provider)) return true;
        if (this.data[provider]) return true;
        if (process.env[`${provider.toUpperCase()}_API_KEY`]) return true;
        if (this.fallbackResolver?.(provider)) return true;
        return false;
    }

    getAuthStatus(provider: string): AuthStatus {
        if (this.data[provider]) {
            return { configured: true, source: "stored" };
        }
        if (this.runtimeOverrides.has(provider)) {
            return { configured: false, source: "runtime", label: "--api-key" };
        }
        const envKeyName = `${provider.toUpperCase()}_API_KEY`;
        if (process.env[envKeyName]) {
            return { configured: false, source: "environment", label: envKeyName };
        }
        if (this.fallbackResolver?.(provider)) {
            return { configured: false, source: "fallback", label: "custom provider config" };
        }
        return { configured: false };
    }

    async getApiKey(providerId: string, options?: { includeFallback?: boolean }): Promise<string | undefined> {
        const runtimeKey = this.runtimeOverrides.get(providerId);
        if (runtimeKey) return runtimeKey;

        const cred = this.data[providerId];
        if (cred?.type === "api_key") {
            return cred.key;
        }

        const envKey = process.env[`${providerId.toUpperCase()}_API_KEY`];
        if (envKey) return envKey;

        if (options?.includeFallback !== false) {
            return this.fallbackResolver?.(providerId) ?? undefined;
        }

        return undefined;
    }

    getOAuthProviders(): any[] {
        return [];
    }
}
