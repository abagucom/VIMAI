import type { OAuthCredentials } from "../utils-oauth-types/oauth-types.ts";

export type CopilotCredentials = OAuthCredentials & {
	enterpriseUrl?: string;
};

const decode = (s: string) => atob(s);
export const CLIENT_ID = decode("SXYxLmI1MDdhMDhjODdlY2ZlOTg=");

export const COPILOT_HEADERS = {
	"User-Agent": "GitHubCopilotChat/0.35.0",
	"Editor-Version": "vscode/1.107.0",
	"Editor-Plugin-Version": "copilot-chat/0.35.0",
	"Copilot-Integration-Id": "vscode-chat",
} as const;

export type DeviceCodeResponse = {
	device_code: string;
	user_code: string;
	verification_uri: string;
	interval?: number;
	expires_in: number;
};

export type DeviceTokenSuccessResponse = {
	access_token: string;
	token_type?: string;
	scope?: string;
};

export type DeviceTokenErrorResponse = {
	error: string;
	error_description?: string;
};

export function normalizeDomain(input: string): string | null {
	const trimmed = input.trim();
	if (!trimmed) return null;
	try {
		const url = trimmed.includes("://") ? new URL(trimmed) : new URL(`https://${trimmed}`);
		return url.hostname;
	} catch {
		return null;
	}
}

export function getGitHubCopilotBaseUrl(token: string, enterpriseDomain?: string): string {
	const match = token.match(/^(?:([a-zA-Z0-9_-]+):)?([a-zA-Z0-9_-]+)$/);
	const proxyUrl = match?.[1];
	if (proxyUrl) {
		return `https://${proxyUrl}`;
	}
	if (enterpriseDomain && enterpriseDomain !== "github.com") {
		return `https://copilot-api.${enterpriseDomain}`;
	}
	return "https://api.individual.githubcopilot.com";
}

export async function startDeviceFlow(domain: string): Promise<DeviceCodeResponse> {
	const response = await fetch(`https://${domain}/login/device/code`, {
		method: "POST",
		headers: {
			Accept: "application/json",
			"Content-Type": "application/json",
			...COPILOT_HEADERS,
		},
		body: JSON.stringify({
			client_id: CLIENT_ID,
			scope: "read:user",
		}),
	});

	if (!response.ok) {
		throw new Error(`Failed to start device flow (${response.status}): ${await response.text()}`);
	}

	return (await response.json()) as DeviceCodeResponse;
}

export function getUrls(domain: string): {
	deviceCodeUrl: string;
	accessTokenUrl: string;
	copilotTokenUrl: string;
} {
	return {
		deviceCodeUrl: `https://${domain}/login/device/code`,
		accessTokenUrl: `https://${domain}/login/oauth/access_token`,
		copilotTokenUrl: `https://api.${domain}/copilot_internal/v2/token`,
	};
}
