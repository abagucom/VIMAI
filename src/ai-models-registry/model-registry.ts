import type { Model } from "../system-layout/messages.js";
import type { AuthStorage } from "../system-core/auth-storage.js";

export class ModelRegistry {
	readonly authStorage?: AuthStorage;
	private models: Model<any>[] = [];
	private error?: string;
	private customProviders = new Map<string, any>();

	constructor(authStorage?: AuthStorage) {
		this.authStorage = authStorage;
	}

	static create(authStorage?: AuthStorage, modelsJsonPath?: string): ModelRegistry {
		return new ModelRegistry(authStorage);
	}

	static inMemory(authStorage?: AuthStorage): ModelRegistry {
		return new ModelRegistry(authStorage);
	}

	refresh(): void {}

	getError(): string | undefined {
		return this.error;
	}

	async getAvailable(): Promise<Model<any>[]> {
		return this.models;
	}

	getAllModels(): Model<any>[] {
		return this.models;
	}

	getModel(provider: string, id: string): Model<any> | undefined {
		return this.models.find((m) => m.provider === provider && m.id === id);
	}

	find(provider: string, id: string): Model<any> | undefined {
		return this.getModel(provider, id);
	}

	isUsingOAuth(model: Model<any>): boolean {
		return false;
	}

	hasConfiguredAuth(model: Model<any>): boolean {
		if (this.authStorage && typeof this.authStorage.hasAuth === "function") {
			return this.authStorage.hasAuth(model.provider);
		}
		return true;
	}

	async getApiKeyAndHeaders(
		model: Model<any>,
	): Promise<
		| { ok: true; apiKey?: string; headers?: Record<string, string> }
		| { ok: false; error: string }
	> {
		if (this.authStorage && typeof this.authStorage.getApiKey === "function") {
			const apiKey = await this.authStorage.getApiKey(model.provider);
			return { ok: true, apiKey, headers: model.headers };
		}
		return { ok: true, apiKey: undefined, headers: model.headers };
	}

	registerProvider(name: string, config: any): void {
		this.customProviders.set(name, config);
	}

	unregisterProvider(name: string): void {
		this.customProviders.delete(name);
	}
}
