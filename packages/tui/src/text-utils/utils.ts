export * from "./utils-grapheme.js";
export * from "./utils-ansi.js";
export * from "../text-wrap-utils/utils-wrapping.js";
export * from "../text-wrap-utils/utils-truncate.js";

export const SUMMARIZATION_SYSTEM_PROMPT = "";
export function serializeConversation(_messages: any[]): string { return ""; }

export interface FileOperations {
	added: any;
	modified: any;
	deleted: any;
	read: any;
	readFiles?: any;
	modifiedFiles?: any;
	edited?: any;
}

export function computeFileLists(_ops: FileOperations): { added: string[]; modified: string[]; deleted: string[]; read: string[]; readFiles: string[]; modifiedFiles: string[] } {
	return { added: [], modified: [], deleted: [], read: [], readFiles: [], modifiedFiles: [] };
}

export function createFileOps(): any {
	return { added: new Set(), modified: new Set(), deleted: new Set(), read: new Set(), edited: new Set(), readFiles: new Set(), modifiedFiles: new Set() };
}

export function extractFileOpsFromMessage(_message: any, _ops?: any): FileOperations {
	return createFileOps();
}

export function formatFileOperations(_readFiles?: any, _modifiedFiles?: any): string {
	return "";
}
