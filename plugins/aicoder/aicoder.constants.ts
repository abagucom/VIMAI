export const AICODER_SIDEBAR_PLUGIN_ID = 'aicoder';
export const SIDEBAR_NAV_ORDER = 30;

export const AICODER_HEADER = 'AICODER';
export const AICODER_ATTACHMENTS_LABEL = '📎 Attachments:';
export const AICODER_DRAFT_PREFIX = 'Prompt: ';
export const AICODER_COMPOSER_LABEL = 'Prompt';
export const AICODER_QUEUED_PROMPT_LABEL = 'Queued';
export const AICODER_ACTIVE_PROMPT_LABEL = 'Sent';
export const AICODER_ROW_MARKER_WIDTH = 2;
export const AICODER_DEFAULT_VIEWPORT_HEIGHT = 20;
export const AICODER_COMPOSER_MAX_VISIBLE_LINES = 6;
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
export const AICODER_QUEUE_SEPARATOR = ' • ';
export const AICODER_QUEUE_ATTACHMENT_SINGULAR = 'attachment';
export const AICODER_QUEUE_ATTACHMENT_PLURAL = 'attachments';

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
export const AICODER_SELECTION_FOREGROUND_COLOR = 'black';
export const AICODER_SELECTION_BACKGROUND_COLOR = 'white';

export const AICODER_SELECT_ALL_SHORTCUTS = ['ctrl+a'];
export const AICODER_COPY_SHORTCUTS = ['ctrl+shift+c', 'ctrl+insert'];
export const AICODER_PASTE_SHORTCUTS = ['ctrl+v', 'ctrl+shift+v', 'shift+insert'];
export const AICODER_CUT_SHORTCUTS = ['ctrl+x', 'shift+delete'];

export const AICODER_CLIPBOARD_COPY_ERROR_PREFIX = 'Unable to copy selection: ';
export const AICODER_CLIPBOARD_CUT_ERROR_PREFIX = 'Unable to cut selection: ';
export const AICODER_CLIPBOARD_PASTE_ERROR_PREFIX = 'Unable to paste from clipboard: ';

export const CODER_READY_STATUS = 'Ready';
export const CODER_MODEL_SWITCHED_PREFIX = 'Model switched to: ';
export const CODER_ATTACH_ERROR = 'Error attaching file';

export const CODER_TOOL_SYSTEM_PROMPT = `
You are a powerful AI assistant running in a terminal environment (VIMAI).
You have access to tools to help the user.
If a tool call is needed, output: TOOL_CALL: name({"arg1": "val1"})
Wait for the result from the system before continuing your response.
Available tools:
- bash: Execute a bash command in the current working directory. Returns stdout and stderr. Output is truncated to last 2000 lines or 50KB.
- edit: Edit a single file using exact text replacement. Uses fuzzy-matching fallback for whitespace/indentation.
- read: Read the contents of a file. For text files, output is truncated. Use offset/limit for large files.
- grep: Search file contents for a pattern. Returns matching lines with file paths and line numbers. Respects .gitignore.
`;

export function toggleIndicator(open: boolean): string {
	return open ? AICODER_EXPANDED_INDICATOR : AICODER_COLLAPSED_INDICATOR;
}

export function yellowToggleIndicator(open: boolean): string {
	return `{yellow-fg}${toggleIndicator(open)}{/yellow-fg}`;
}

export function labeledToggleText(label: string, open: boolean): string {
	return `${label}: ${yellowToggleIndicator(open)}`;
}

export function labeledValueToggleText(label: string, value: string, open: boolean): string {
	return `${label}: ${value} ${yellowToggleIndicator(open)}`;
}

export function labeledValueText(label: string, value: string): string {
	return `${label}: ${value}`;
}

export function showModeText(metadataParsed: boolean): string {
	return metadataParsed ? 'Parsed' : 'Raw';
}

export function providerHeaderText(provider: string, open: boolean): string {
	return labeledValueToggleText(AICODER_PROVIDER_LABEL, provider, open);
}

export function modelHeaderText(model: string, open: boolean): string {
	return labeledValueToggleText(AICODER_MODEL_LABEL, model, open);
}

export function viewHeaderText(metadataParsed: boolean): string {
	return showModeText(metadataParsed);
}

export function metadataToggleText(open: boolean): string {
	return labeledToggleText(AICODER_METADATA_LABEL, open);
}

export function metadataViewText(metadataParsed: boolean): string {
	return labeledValueText(AICODER_VIEW_LABEL, `{yellow-fg}${showModeText(metadataParsed)}{/yellow-fg}`);
}

export function queuedPromptHeaderText(position: number, attachmentCount: number, status: 'queued' | 'active' = 'queued'): string {
	const attachmentLabel = attachmentCount === 1 ? AICODER_QUEUE_ATTACHMENT_SINGULAR : AICODER_QUEUE_ATTACHMENT_PLURAL;
	const attachmentText = attachmentCount > 0 ? `${AICODER_QUEUE_SEPARATOR}${attachmentCount} ${attachmentLabel}` : '';
	const promptLabel = status === 'active' ? AICODER_ACTIVE_PROMPT_LABEL : AICODER_QUEUED_PROMPT_LABEL;
	return `${promptLabel} ${position}${attachmentText}`;
}
