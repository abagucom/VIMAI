import { readFileSync } from "node:fs";
import type { ExtensionRunner } from "../plugins-tool-view/index.js";
import type { ResourceLoader } from "../plugins-runner-events/resource-loader.js";
import { stripFrontmatter } from "../utils/text/frontmatter.js";
import type { Message, TextContent } from "@earendil-works/vimai-ai";

export async function tryExecuteExtensionCommand(
	runner: ExtensionRunner,
	text: string,
): Promise<boolean> {
	const spaceIndex = text.indexOf(" ");
	const commandName = spaceIndex === -1 ? text.slice(1) : text.slice(1, spaceIndex);
	const args = spaceIndex === -1 ? "" : text.slice(spaceIndex + 1);

	const command = runner.getCommand(commandName);
	if (!command) return false;

	const ctx = runner.createCommandContext();
	try {
		await command.handler(args, ctx);
		return true;
	} catch (err) {
		runner.emitError({
			extensionPath: `command:${commandName}`,
			event: "command",
			error: err instanceof Error ? err.message : String(err),
		});
		return true;
	}
}

export function expandSkillCommand(
	resourceLoader: ResourceLoader,
	runner: ExtensionRunner,
	text: string,
): string {
	if (!text.startsWith("/skill:")) return text;

	const spaceIndex = text.indexOf(" ");
	const skillName = spaceIndex === -1 ? text.slice(7) : text.slice(7, spaceIndex);
	const args = spaceIndex === -1 ? "" : text.slice(spaceIndex + 1).trim();

	const skill = resourceLoader.getSkills().skills.find((s) => s.name === skillName);
	if (!skill) return text;

	try {
		const content = readFileSync(skill.filePath, "utf-8");
		const body = stripFrontmatter(content).trim();
		const skillBlock = `<skill name="${skill.name}" location="${skill.filePath}">\nReferences are relative to ${skill.baseDir}.\n\n${body}\n</skill>`;
		return args ? `${skillBlock}\n\n${args}` : skillBlock;
	} catch (err) {
		runner.emitError({
			extensionPath: skill.filePath,
			event: "skill_expansion",
			error: err instanceof Error ? err.message : String(err),
		});
		return text;
	}
}

export function throwIfExtensionCommand(runner: ExtensionRunner, text: string): void {
	const spaceIndex = text.indexOf(" ");
	const commandName = spaceIndex === -1 ? text.slice(1) : text.slice(1, spaceIndex);
	const command = runner.getCommand(commandName);

	if (command) {
		throw new Error(
			`Extension command "/${commandName}" cannot be queued. Use prompt() or execute the command when not streaming.`,
		);
	}
}

export function extractUserMessageText(content: string | Array<{ type: string; text?: string }>): string {
	if (typeof content === "string") return content;
	if (Array.isArray(content)) {
		return content
			.filter((c): c is { type: "text"; text: string } => c.type === "text")
			.map((c) => c.text)
			.join("");
	}
	return "";
}

export function getUserMessageText(message: Message): string {
	if (message.role !== "user") return "";
	const content = message.content;
	if (typeof content === "string") return content;
	const textBlocks = content.filter((c) => c.type === "text");
	return textBlocks.map((c) => (c as TextContent).text).join("");
}

