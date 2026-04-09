export const AICODER_SIDEBAR_PLUGIN_ID = 'aicoder';
export const SIDEBAR_NAV_ORDER = 30;

export const AICODER_HEADER = 'AICODER';
export const AICODER_TRANSCRIPT_HEADER = '--- Transcript ---';
export const AICODER_ATTACHMENTS_LABEL = '📎 Attachments:';
export const AICODER_DRAFT_PREFIX = 'Draft: ';
export const AICODER_HINT = '(Enter: send, C-l: clear, C-a: add file)';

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
