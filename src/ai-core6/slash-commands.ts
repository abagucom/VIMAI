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
	{ name: "session", description: "Session info and metadata" },
	{ name: "scoped-models", description: "Manage scoped models" },
	{ name: "login", description: "Manage provider auth" },
	{ name: "logout", description: "Logout provider" },
	{ name: "name", description: "Set session name" },
	{ name: "changelog", description: "View changelog summary" },
	{ name: "hotkeys", description: "Show keyboard shortcuts" },
	{ name: "fork", description: "Fork session branch" },
	{ name: "clone", description: "Clone session" },
	{ name: "tree", description: "Show session tree" },
	{ name: "new", description: "Start new session" },
	{ name: "resume", description: "Resume session" },
	{ name: "reload", description: "Reload runtime resources" },
	{ name: "quit", description: "Quit application" },
	{ name: "settings", description: "Open settings" },
	{ name: "import", description: "Import session" },
	{ name: "copy", description: "Copy last assistant response" },
];
