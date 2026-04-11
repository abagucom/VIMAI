export const AICODER_SIDEBAR_PLUGIN_ID = 'aicoder';
export const SIDEBAR_NAV_ORDER = 30;

export const AICODER_HEADER = 'AICODER';
export const AICODER_ATTACHMENTS_LABEL = '📎 Attachments:';
export const AICODER_DRAFT_PREFIX = 'Prompt: ';
export const AICODER_ROW_MARKER_WIDTH = 2;
export const AICODER_COLLAPSED_INDICATOR = '[+]';
export const AICODER_EXPANDED_INDICATOR = '[-]';
export const AICODER_PROVIDER_LABEL = 'Provider';
export const AICODER_MODEL_LABEL = 'Model';
export const AICODER_VIEW_LABEL = 'View';
export const AICODER_METADATA_LABEL = 'Metadata';
export const AICODER_METADATA_FIELD_LABEL = 'field';
export const AICODER_METADATA_VALUE_LABEL = 'value';
export const AICODER_NANOSECONDS_PER_MILLISECOND = 1_000_000;
export const AICODER_REQUEST_PROGRESS_LABEL = 'Request sent to Ollama';
export const AICODER_PROGRESS_INTERVAL_MS = 150;
export const AICODER_PROGRESS_FRAMES = ['|', '/', '-', '\\'] as const;

export const AICODER_METADATA_FIELDS = [
	{ key: 'model', label: 'model' },
	{ key: 'created_at', label: 'created at' },
	{ key: 'done', label: 'done' },
	{ key: 'done_reason', label: 'done reason' },
	{ key: 'prompt_eval_count', label: 'prompt tokens' },
	{ key: 'eval_count', label: 'response tokens' },
	{ key: 'total_duration', label: 'total duration' },
	{ key: 'load_duration', label: 'load duration' },
	{ key: 'prompt_eval_duration', label: 'prompt eval' },
	{ key: 'eval_duration', label: 'response eval' },
] as const;

export type AICoderOptionKey = 'temperature' | 'top_p' | 'top_k' | 'num_ctx' | 'repeat_penalty';
export type AICoderOptionId = AICoderOptionKey | 'reset';

export const AICODER_OPTION_DEFINITIONS: Array<{ key: AICoderOptionId; label: string }> = [
	{ key: 'temperature', label: 'temperature' },
	{ key: 'top_p', label: 'top_p' },
	{ key: 'top_k', label: 'top_k' },
	{ key: 'num_ctx', label: 'context size' },
	{ key: 'repeat_penalty', label: 'repeat penalty' },
	{ key: 'reset', label: 'reset values' },
];

export const AICODER_USER_COLOR = 'green';
export const AICODER_ASSISTANT_COLOR = 'cyan';
export const AICODER_SYSTEM_COLOR = 'gray';
export const AICODER_HIGHLIGHT_COLOR = 'yellow';
export const AICODER_ERROR_COLOR = 'red';

export const CODER_READY_STATUS = 'Ready';
export const CODER_MODEL_SWITCHED_PREFIX = 'Model switched to: ';
export const CODER_ATTACH_ERROR = 'Error attaching file';

export const CODER_TOOL_SYSTEM_PROMPT = `
You are a powerful AI assistant running in a terminal environment (VIMAI).
You have access to tools to help the user.
If a tool call is needed, output: TOOL_CALL: name({"arg1": "val1"})
Wait for the result from the system before continuing your response.
Available tools:
- run_linux: Run a shell command in the workspace.
- fetch_webpage: Fetch the content of a web page.
`;

export function toggleIndicator(open: boolean): string {
	return open ? AICODER_EXPANDED_INDICATOR : AICODER_COLLAPSED_INDICATOR;
}

export function providerHeaderText(provider: string, open: boolean): string {
	return `${AICODER_PROVIDER_LABEL}: ${provider}${toggleIndicator(open)}`;
}

export function modelHeaderText(model: string, open: boolean): string {
	return `${AICODER_MODEL_LABEL}:${model}${toggleIndicator(open)}`;
}

export function viewHeaderText(markdownParsed: boolean): string {
	return markdownParsed ? 'Parsed' : 'Raw';
}

export function metadataToggleText(open: boolean): string {
	return `${AICODER_METADATA_LABEL}: ${toggleIndicator(open)}`;
}
