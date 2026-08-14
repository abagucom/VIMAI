declare module "@earendil-works/vimai-ai/oauth" {
	export interface OAuthCredentials {
		expires: number;
		[key: string]: unknown;
	}

	export interface OAuthDeviceCodeInfo {
		verificationUri: string;
		verificationUrl?: string;
		userCode: string;
		[key: string]: unknown;
	}

	export interface OAuthLoginCallbacks {
		onDeviceCode?(info: OAuthDeviceCodeInfo): void;
		[key: string]: unknown;
	}

	export interface OAuthProviderInterface {
		id: string;
		name: string;
		login(callbacks?: OAuthLoginCallbacks): Promise<OAuthCredentials>;
		refreshToken(credentials: OAuthCredentials): Promise<OAuthCredentials>;
		getApiKey(credentials: OAuthCredentials): string;
		[key: string]: unknown;
	}

	export interface OAuthSelectOption {
		id: string;
		label: string;
		description?: string;
	}

	export interface OAuthSelectPrompt {
		options: OAuthSelectOption[];
		message: string;
		[key: string]: unknown;
	}

	export function getOAuthProviders(): OAuthProviderInterface[];
	export function getOAuthProvider(providerId: string): OAuthProviderInterface | undefined;
	export function getOAuthApiKey(
		providerId: string,
		credentials: Record<string, OAuthCredentials>,
	): Promise<{ apiKey: string; newCredentials: OAuthCredentials } | null>;
	export function registerOAuthProvider(provider: OAuthProviderInterface): void;
	export function resetOAuthProviders(): void;
}
