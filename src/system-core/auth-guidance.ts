export function formatNoModelsAvailableMessage(): string {
	return "No models available. Please set up API keys or login to a provider.";
}

export function formatNoApiKeyFoundMessage(provider: string): string {
	return `No API key found for provider "${provider}". Please configure an API key or log in.`;
}

export function formatNoModelSelectedMessage(): string {
	return "No model selected. Please select a model.";
}
