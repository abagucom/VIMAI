import type { AgentMessage, CompactionEntry, SessionTreeEntry } from "../agent-core/types.js";

export interface CompactionDetails {
	readFiles: string[];
	modifiedFiles: string[];
}

export interface FileOperations {
	read: Set<string>;
	edited: Set<string>;
	written: Set<string>;
}

export function createFileOps(): FileOperations {
	return { read: new Set(), edited: new Set(), written: new Set() };
}

export function extractFileOpsFromMessage(msg: AgentMessage, fileOps: FileOperations): void {
	if (msg.role === "assistant" && Array.isArray(msg.content)) {
		for (const block of msg.content) {
			if (block.type === "toolCall") {
				const args = block.arguments as Record<string, unknown>;
				if (typeof args?.path === "string") {
					if (block.name === "read" || block.name === "view") fileOps.read.add(args.path);
					if (block.name === "edit") fileOps.edited.add(args.path);
					if (block.name === "write") fileOps.written.add(args.path);
				}
			}
		}
	}
}

export function extractFileOperations(
	messages: AgentMessage[],
	entries: SessionTreeEntry[],
	prevCompactionIndex: number,
): FileOperations {
	const fileOps = createFileOps();
	if (prevCompactionIndex >= 0) {
		const prevCompaction = entries[prevCompactionIndex] as CompactionEntry;
		if (!prevCompaction.fromHook && prevCompaction.details) {
			const details = prevCompaction.details as CompactionDetails;
			if (Array.isArray(details.readFiles)) for (const f of details.readFiles) fileOps.read.add(f);
			if (Array.isArray(details.modifiedFiles)) for (const f of details.modifiedFiles) fileOps.edited.add(f);
		}
	}
	for (const msg of messages) extractFileOpsFromMessage(msg, fileOps);
	return fileOps;
}

export function computeFileLists(fileOps: FileOperations): { readFiles: string[]; modifiedFiles: string[] } {
	const readOnly = Array.from(fileOps.read).filter((f) => !fileOps.edited.has(f) && !fileOps.written.has(f));
	return { readFiles: readOnly, modifiedFiles: [...Array.from(fileOps.edited), ...Array.from(fileOps.written)] };
}

export function formatFileOperations(readFiles: string[], modifiedFiles: string[]): string {
	let str = "";
	if (readFiles.length > 0) {
		str += "\n\n### Read Files\n";
		for (const f of readFiles) str += `- \`${f}\`\n`;
	}
	if (modifiedFiles.length > 0) {
		str += "\n\n### Modified Files\n";
		for (const f of modifiedFiles) str += `- \`${f}\`\n`;
	}
	return str;
}
