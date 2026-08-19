import type { OAuthCredentials, OAuthLoginCallbacks, OAuthProviderId } from "@earendil-works/vimai-ai/oauth";
import { getOAuthApiKey, getOAuthProvider } from "@earendil-works/vimai-ai/oauth";
import type { AuthCredential, AuthStorageBackend, AuthStorageData } from "./auth-storage.js";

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
		try {
			const result = await refreshFn(providerId);
			if (result) {
				return result.apiKey;
			}
		} catch (error) {
			recordErrorFn(error);
			reloadFn();
			const updatedCred = getCredFn(providerId);
			if (updatedCred?.type === "oauth" && Date.now() < updatedCred.expires) {
				return provider.getApiKey(updatedCred as any);
			}
			return undefined;
		}
	} else {
		return provider.getApiKey(cred as any);
	}
	return undefined;
}
