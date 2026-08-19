import type { SettingItem } from "@earendil-works/vimai-tui";
import { formatHttpIdleTimeoutMs, HTTP_IDLE_TIMEOUT_CHOICES } from "../system-export/http-dispatcher.js";
import type { SettingsConfig } from "../interactive-selectors-settings/settings-selector-types.js";

export function buildSettingItems(config: SettingsConfig, supportsImages: boolean): SettingItem[] {
	const items: SettingItem[] = [
		{
			id: "autocompact",
			label: "Auto-compaction",
			description: "Automatically compact session when context size is high",
			currentValue: config.autoCompact ? "true" : "false",
			values: ["true", "false"],
		},
		{
			id: "thinking-level",
			label: "Reasoning effort",
			description: "Amount of reasoning output to request from model",
			currentValue: config.thinkingLevel,
			values: config.availableThinkingLevels,
		},
		{
			id: "theme",
			label: "Theme",
			description: "Color scheme for the interface",
			currentValue: config.currentTheme,
			values: config.availableThemes,
		},
		{
			id: "steering-mode",
			label: "Steering mode",
			description: "How user steering messages are processed during multi-turn tools",
			currentValue: config.steeringMode,
			values: ["all", "one-at-a-time"],
		},
		{
			id: "follow-up-mode",
			label: "Follow-up mode",
			description: "How follow-up messages are processed",
			currentValue: config.followUpMode,
			values: ["all", "one-at-a-time"],
		},
		{
			id: "transport",
			label: "Transport",
			description: "Network protocol for API requests (auto = protocol default)",
			currentValue: config.transport,
			values: ["auto", "sse", "websocket", "websocket-cached"],
		},
		{
			id: "http-idle-timeout",
			label: "HTTP idle timeout",
			description: "Close HTTP connections after idle duration (0 = infinity)",
			currentValue: formatHttpIdleTimeoutMs(config.httpIdleTimeoutMs),
			values: HTTP_IDLE_TIMEOUT_CHOICES.map((choice) => formatHttpIdleTimeoutMs(choice)),
		},
		{
			id: "hide-thinking",
			label: "Hide reasoning",
			description: "Hide reasoning/thinking blocks in assistant messages",
			currentValue: config.hideThinkingBlock ? "true" : "false",
			values: ["true", "false"],
		},
		{
			id: "collapse-changelog",
			label: "Collapse changelog",
			description: "Collapse release notes / changelog on startup",
			currentValue: config.collapseChangelog ? "true" : "false",
			values: ["true", "false"],
		},
		{
			id: "quiet-startup",
			label: "Quiet startup",
			description: "Hide welcome banner and changelog on startup",
			currentValue: config.quietStartup ? "true" : "false",
			values: ["true", "false"],
		},
		{
			id: "install-telemetry",
			label: "Install telemetry",
			description: "Allow anonymous install/update ping",
			currentValue: config.enableInstallTelemetry ? "true" : "false",
			values: ["true", "false"],
		},
		{
			id: "double-escape-action",
			label: "Double-Escape action",
			description: "Action to perform when pressing Escape twice in input",
			currentValue: config.doubleEscapeAction,
			values: ["tree", "fork", "none"],
		},
		{
			id: "tree-filter-mode",
			label: "Tree filter mode",
			description: "Initial message filter mode when opening session tree",
			currentValue: config.treeFilterMode,
			values: ["default", "no-tools", "user-only", "labeled-only", "all"],
		},
		{
			id: "warnings",
			label: "Warning dialogs",
			description: "Configure which warning messages are displayed",
			currentValue: "Configure...",
			values: ["Configure..."],
		},
	];

	if (supportsImages) {
		items.splice(1, 0, {
			id: "show-images",
			label: "Show images",
			description: "Render images inline in terminal using Kitty protocol",
			currentValue: config.showImages ? "true" : "false",
			values: ["true", "false"],
		});
		items.splice(2, 0, {
			id: "image-width-cells",
			label: "Image width",
			description: "Preferred inline image width in terminal cells",
			currentValue: String(config.imageWidthCells),
			values: ["60", "80", "120"],
		});
	}

	items.splice(supportsImages ? 3 : 1, 0, {
		id: "auto-resize-images",
		label: "Auto-resize images",
		description: "Resize large images to 2000x2000 max for better model compatibility",
		currentValue: config.autoResizeImages ? "true" : "false",
		values: ["true", "false"],
	});

	const autoResizeIndex = items.findIndex((item) => item.id === "auto-resize-images");
	items.splice(autoResizeIndex + 1, 0, {
		id: "block-images",
		label: "Block images",
		description: "Prevent images from being sent to LLM providers",
		currentValue: config.blockImages ? "true" : "false",
		values: ["true", "false"],
	});

	const blockImagesIndex = items.findIndex((item) => item.id === "block-images");
	items.splice(blockImagesIndex + 1, 0, {
		id: "skill-commands",
		label: "Skill commands",
		description: "Register skills as /skill:name commands",
		currentValue: config.enableSkillCommands ? "true" : "false",
		values: ["true", "false"],
	});

	const skillCommandsIndex = items.findIndex((item) => item.id === "skill-commands");
	items.splice(skillCommandsIndex + 1, 0, {
		id: "show-hardware-cursor",
		label: "Show hardware cursor",
		description: "Show the terminal cursor while still positioning it for IME support",
		currentValue: config.showHardwareCursor ? "true" : "false",
		values: ["true", "false"],
	});

	const hardwareCursorIndex = items.findIndex((item) => item.id === "show-hardware-cursor");
	items.splice(hardwareCursorIndex + 1, 0, {
		id: "editor-padding",
		label: "Editor padding",
		description: "Horizontal padding for input editor (0-3)",
		currentValue: String(config.editorPaddingX),
		values: ["0", "1", "2", "3"],
	});

	const editorPaddingIndex = items.findIndex((item) => item.id === "editor-padding");
	items.splice(editorPaddingIndex + 1, 0, {
		id: "autocomplete-max-visible",
		label: "Autocomplete max items",
		description: "Max visible items in autocomplete dropdown (3-20)",
		currentValue: String(config.autocompleteMaxVisible),
		values: ["3", "5", "7", "10", "15", "20"],
	});

	const autocompleteIndex = items.findIndex((item) => item.id === "autocomplete-max-visible");
	items.splice(autocompleteIndex + 1, 0, {
		id: "clear-on-shrink",
		label: "Clear on shrink",
		description: "Clear empty rows when content shrinks (may cause flicker)",
		currentValue: config.clearOnShrink ? "true" : "false",
		values: ["true", "false"],
	});

	const clearOnShrinkIndex = items.findIndex((item) => item.id === "clear-on-shrink");
	items.splice(clearOnShrinkIndex + 1, 0, {
		id: "terminal-progress",
		label: "Terminal progress",
		description: "Show OSC 9;4 progress indicators in the terminal tab bar",
		currentValue: config.showTerminalProgress ? "true" : "false",
		values: ["true", "false"],
	});

	return items;
}
