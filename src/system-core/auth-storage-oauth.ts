export type OAuthProviderId = string;

export interface OAuthCredentials {
	access_token?: string;
	refresh_token?: string;
	expires?: number;
	[key: string]: any;
}

export interface OAuthLoginCallbacks {
	onAuthUrl?: (url: string) => void;
	onPrompt?: (prompt: string) => Promise<string>;
}

export interface OAuthProvider {
	id: string;
	name: string;
	login: (callbacks: OAuthLoginCallbacks) => Promise<OAuthCredentials>;
	getApiKey: (credentials: OAuthCredentials) => string;
	refreshToken: (credentials: OAuthCredentials) => Promise<OAuthCredentials>;
}

const oauthProviders = new Map<string, OAuthProvider>();

export function getOAuthProviders(): OAuthProvider[] {
	return Array.from(oauthProviders.values());
}

export function getOAuthProvider(providerId: string): OAuthProvider | undefined {
	return oauthProviders.get(providerId);
}

export async function getOAuthApiKey(
	providerId: string,
	credentialsMap: Record<string, OAuthCredentials>,
): Promise<{ apiKey: string; newCredentials: OAuthCredentials } | null> {
	const provider = getOAuthProvider(providerId);
	const creds = credentialsMap[providerId];
	if (!provider || !creds) return null;
	const newCredentials = await provider.refreshToken(creds);
	const apiKey = provider.getApiKey(newCredentials);
	return { apiKey, newCredentials };
}

const PROVIDER_ENV_MAP: Record<string, string[]> = {
	anthropic: ["ANTHROPIC_API_KEY"],
	openai: ["OPENAI_API_KEY"],
	google: ["GEMINI_API_KEY", "GOOGLE_API_KEY"],
	mistral: ["MISTRAL_API_KEY"],
	groq: ["GROQ_API_KEY"],
	cerebras: ["CEREBRAS_API_KEY"],
	xai: ["XAI_API_KEY"],
	openrouter: ["OPENROUTER_API_KEY"],
};

export function findEnvKeys(provider: string): string[] {
	const lower = provider.toLowerCase();
	if (PROVIDER_ENV_MAP[lower]) {
		return PROVIDER_ENV_MAP[lower];
	}
	const candidate = `${provider.toUpperCase().replace(/[^A-Z0-9]/g, "_")}_API_KEY`;
	return [candidate];
}

export function getEnvApiKey(provider: string): string | undefined {
	const keys = findEnvKeys(provider);
	for (const key of keys) {
		const val = process.env[key];
		if (val && val.trim().length > 0) {
			return val.trim();
		}
	}
	return undefined;
}
export interface AuthCredential {
	type: string;
	key?: string;
	[key: string]: any;
}

export type ApiKeyCredential = AuthCredential;
export type OAuthCredential = AuthCredential;
export type AuthStatus = any;
export type LockResult<T> = { result: T; next?: string };

export interface AuthStorageData {
	credentials?: Record<string, AuthCredential>;
	[provider: string]: any;
}

export class AuthStorageBackend {
	constructor(public filePath?: string) {}

	async withLockAsync<T>(fn: (current: any) => Promise<T>): Promise<T> {
		return fn({ credentials: {} });
	}

	withLock<T>(fn: (current: any) => T): T {
		return fn({ credentials: {} });
	}
}

export class FileAuthStorageBackend extends AuthStorageBackend {}
export class InMemoryAuthStorageBackend extends AuthStorageBackend {}

export function parseAuthStorageData(content: string | Record<string, any> | undefined): AuthStorageData {
	if (!content) {
		return {};
	}
	if (typeof content === "object") {
		return content as AuthStorageData;
	}
	return JSON.parse(content) as AuthStorageData;
}

export async function loginOAuthProvider(
	providerId: OAuthProviderId,
	callbacks: OAuthLoginCallbacks,
	setCred: (provider: string, cred: AuthCredential) => void,
): Promise<void> {
	const provider = getOAuthProvider(providerId);
	if (!provider) {
		throw new Error(`Unknown OAuth provider: ${providerId}`);
	}

	const credentials = await provider.login(callbacks);
	setCred(providerId, { type: "oauth", ...credentials });
}

export async function refreshOAuthTokenWithLock(
	backend: AuthStorageBackend,
	parseStorageData: (raw: string | undefined) => AuthStorageData,
	onUpdateData: (data: AuthStorageData) => void,
	providerId: OAuthProviderId,
): Promise<{ apiKey: string; newCredentials: OAuthCredentials } | null> {
	const provider = getOAuthProvider(providerId);
	if (!provider) {
		return null;
	}

	return (await backend.withLockAsync(async (current: any): Promise<any> => {
		const currentData = parseStorageData(current);
		onUpdateData(currentData);

		const cred = currentData[providerId];
		if (cred?.type !== "oauth") {
			return { result: null };
		}

		if (Date.now() < cred.expires) {
			return { result: { apiKey: provider.getApiKey(cred), newCredentials: cred } };
		}

		const oauthCreds: Record<string, OAuthCredentials> = {};
		for (const [key, value] of Object.entries(currentData)) {
			if ((value as any)?.type === "oauth") {
				oauthCreds[key] = value as any;
			}
		}

		const refreshed = await getOAuthApiKey(providerId, oauthCreds);
		if (!refreshed) {
			return { result: null };
		}

		const merged: AuthStorageData = {
			...currentData,
			[providerId]: { type: "oauth", ...refreshed.newCredentials },
		};
		onUpdateData(merged);
		return { result: refreshed, next: JSON.stringify(merged, null, 2) };
	})) as any;
}

export async function resolveOAuthApiKey(
	providerId: OAuthProviderId,
	cred: AuthCredential & { type: "oauth" },
	refreshFn: (providerId: OAuthProviderId) => Promise<{ apiKey: string } | null>,
	reloadFn: () => void,
	getCredFn: (providerId: string) => AuthCredential | undefined,
	recordErrorFn: (error: unknown) => void,
): Promise<string | undefined> {
	const provider = getOAuthProvider(providerId);
	if (!provider) {
		return undefined;
	}

	const needsRefresh = Date.now() >= cred.expires;
	if (needsRefresh) {
		{
			const result = await refreshFn(providerId);
			if (result) {
				return result.apiKey;
			}
		}
	} else {
		return provider.getApiKey(cred as any);
	}
	return undefined;
}
