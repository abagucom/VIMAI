import * as os from "node:os";
import { stripAnsi } from "../../packages/tui/src/text-utils/utils-ansi.js";
import { sanitizeBinaryOutput } from "../utils/process/shell.js";

export function shortenPath(path: unknown): string {
	if (typeof path !== "string") return "";
	const home = os.homedir();
	if (path.startsWith(home)) {
		return `~${path.slice(home.length)}`;
	}
	return path;
}

export function str(value: unknown): string | null {
	if (typeof value === "string") return value;
	if (value == null) return "";
	return null;
}

export function replaceTabs(text: string): string {
	if (typeof text !== "string") return "";
	return text.replace(/\t/g, "   ");
}

export function normalizeDisplayText(text: string): string {
	if (typeof text !== "string") return "";
	return text.replace(/\r/g, "");
}

export function getTextOutput(
	result: { content: Array<{ type: string; text?: string }> } | undefined,
	_showImages?: boolean,
): string {
	if (!result) return "";

	const textBlocks = result.content.filter((c) => c.type === "text");

	return textBlocks
		.map((c) => {
			const safeText = c.text ?? "";
			const stripped = typeof safeText === "string" ? stripAnsi(safeText) : "";
			const sanitized = sanitizeBinaryOutput(stripped);
			return typeof sanitized === "string" ? sanitized.replace(/\r/g, "") : "";
		})
		.join("\n");
}

export function invalidArgText(theme: { fg: (name: any, text: string) => string }): string {
	return theme.fg("error", "[invalid arg]");
}
