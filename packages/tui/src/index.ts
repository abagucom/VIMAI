// Core TUI interfaces and classes

// Autocomplete support
export {
	type AutocompleteItem,
	type AutocompleteProvider,
	type AutocompleteSuggestions,
	CombinedAutocompleteProvider,
	type SlashCommand,
} from "./autocomplete-utils/autocomplete.ts";
// Components
export { Box } from "./base-components/box.ts";
export { CancellableLoader } from "./widget-components/cancellable-loader.ts";
export { Editor, type EditorOptions, type EditorTheme } from "./input-components/editor.ts";
export { Input } from "./input-components/input.ts";
export { Loader, type LoaderIndicatorOptions } from "./widget-components/loader.ts";
export { type DefaultTextStyle, Markdown, type MarkdownTheme } from "./markdown-components/markdown.ts";
export {
	type SelectItem,
	SelectList,
	type SelectListLayoutOptions,
	type SelectListTheme,
	type SelectListTruncatePrimaryContext,
} from "./widget-components/select-list.ts";
export { type SettingItem, SettingsList, type SettingsListTheme } from "./widget-components/settings-list.ts";
export { Spacer } from "./base-components/spacer.ts";
export { Text } from "./base-components/text.ts";
export { TruncatedText } from "./base-components/truncated-text.ts";
// Editor component interface (for custom editors)
export type { EditorComponent } from "./editor-components/editor-component.ts";
// Fuzzy matching
export { type FuzzyMatch, fuzzyFilter, fuzzyMatch } from "./state-utils/fuzzy.ts";
// Keybindings
export {
	getKeybindings,
	type Keybinding,
	type KeybindingConflict,
	type KeybindingDefinition,
	type KeybindingDefinitions,
	type Keybindings,
	type KeybindingsConfig,
	KeybindingsManager,
	setKeybindings,
	TUI_KEYBINDINGS,
} from "./keyboard-matchers/keybindings.ts";
// Keyboard input handling
export {
	decodeKittyPrintable,
	isKeyRelease,
	isKeyRepeat,
	isKittyProtocolActive,
	Key,
	type KeyEventType,
	type KeyId,
	matchesKey,
	parseKey,
	setKittyProtocolActive,
} from "./keyboard-keys/keys.ts";
// Input buffering for batch splitting
export { StdinBuffer, type StdinBufferEventMap, type StdinBufferOptions } from "./keyboard-input/stdin-buffer.ts";
// Terminal interface and implementations
export { ProcessTerminal, type Terminal } from "./terminal-engine/terminal.ts";
export {
	type Component,
	Container,
	CURSOR_MARKER,
	type Focusable,
	isFocusable,
	type OverlayAnchor,
	type OverlayHandle,
	type OverlayMargin,
	type OverlayOptions,
	type SizeValue,
	TUI,
} from "./tui-engine/tui.ts";
// Utilities
export { truncateToWidth, visibleWidth, wrapTextWithAnsi } from "./text-utils/utils.ts";
