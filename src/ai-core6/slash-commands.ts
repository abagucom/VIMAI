export interface SlashCommandInfo {
	name: string;
	description: string;
}

export const BUILTIN_SLASH_COMMANDS: SlashCommandInfo[] = [
	{ name: "clear", description: "Clear conversation history" },
	{ name: "compact", description: "Compact current session context" },
	{ name: "export", description: "Export session history" },
	{ name: "help", description: "Show available commands" },
	{ name: "model", description: "Switch current model" },
];
