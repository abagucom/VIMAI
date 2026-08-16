export type Result<TValue, TError> = { ok: true; value: TValue } | { ok: false; error: TError };

export function ok<TValue, TError>(value: TValue): Result<TValue, TError> {
	return { ok: true, value };
}

export function err<TValue, TError>(error: TError): Result<TValue, TError> {
	return { ok: false, error };
}

export function getOrThrow<TValue, TError>(result: Result<TValue, TError>): TValue {
	if (result.ok) return result.value;
	throw result.error;
}

export function getOrUndefined<TValue extends object, TError>(result: Result<TValue, TError>): TValue | undefined {
	return result.ok ? result.value : undefined;
}

export function toError(error: unknown): Error {
	if (error instanceof Error) return error;
	return new Error(typeof error === "string" ? error : String(error));
}

export type FileKind = "file" | "directory" | "symlink";

export type FileErrorCode =
	| "not_found"
	| "permission_denied"
	| "is_directory"
	| "not_directory"
	| "exists"
	| "cancelled"
	| "invalid_path"
	| "io_error"
	| "not_empty"
	| "symlink_loop"
	| "invalid"
	| "aborted";

export class FileError extends Error {
	readonly code: FileErrorCode;
	readonly path?: string;

	constructor(code: FileErrorCode, message: string, path?: string) {
		super(message);
		this.name = "FileError";
		this.code = code;
		this.path = path;
	}
}

export type ExecutionErrorCode =
	| "aborted"
	| "timeout"
	| "process_spawn_failed"
	| "command_failed"
	| "non_zero_exit"
	| "not_allowed"
	| "invalid_command"
	| "spawn_error"
	| "callback_error"
	| "unknown"
	| "shell_unavailable";

export class ExecutionError extends Error {
	readonly code: ExecutionErrorCode;
	readonly command?: string;

	constructor(code: ExecutionErrorCode, message: string, command?: string) {
		super(message);
		this.name = "ExecutionError";
		this.code = code;
		this.command = command;
	}
}

export type CompactionErrorCode = "aborted" | "summarization_failed" | "invalid_session" | "no_messages_to_compact";

export class CompactionError extends Error {
	readonly code: CompactionErrorCode;

	constructor(code: CompactionErrorCode, message: string) {
		super(message);
		this.name = "CompactionError";
		this.code = code;
	}
}

export type BranchSummaryErrorCode = "aborted" | "summarization_failed" | "invalid_branch";

export class BranchSummaryError extends Error {
	readonly code: BranchSummaryErrorCode;

	constructor(code: BranchSummaryErrorCode, message: string) {
		super(message);
		this.name = "BranchSummaryError";
		this.code = code;
	}
}

export type SessionErrorCode =
	| "session_not_found"
	| "invalid_session_format"
	| "read_error"
	| "write_error"
	| "entry_not_found"
	| "invalid_tree_state"
	| "not_found"
	| "invalid_session"
	| "invalid_entry"
	| "invalid_fork_target"
	| "aborted";

export class SessionError extends Error {
	readonly code: SessionErrorCode;

	constructor(code: SessionErrorCode, message: string) {
		super(message);
		this.name = "SessionError";
		this.code = code;
	}
}

export type AgentHarnessErrorCode =
	| "invalid_configuration"
	| "session_not_loaded"
	| "operation_in_progress"
	| "model_not_found"
	| "api_key_missing"
	| "aborted"
	| "execution_failed"
	| "invalid_state"
	| "invalid_argument"
	| "busy"
	| "unknown"
	| "session"
	| "compaction"
	| "branch_summary"
	| "hook";

export class AgentHarnessError extends Error {
	readonly code: AgentHarnessErrorCode;

	constructor(code: AgentHarnessErrorCode, message: string, cause?: unknown) {
		super(message, cause !== undefined ? { cause } : undefined);
		this.name = "AgentHarnessError";
		this.code = code;
	}
}
