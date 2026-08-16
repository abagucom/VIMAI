// Core TUI interfaces and classes

// Autocomplete support
export {
	type AutocompleteItem,
	type AutocompleteProvider,
	type AutocompleteSuggestions,
	CombinedAutocompleteProvider,
	type SlashCommand,
} from "./utils/autocomplete/autocomplete.ts";
// Components
export { Box } from "./components/base/box.ts";
export { CancellableLoader } from "./components/widgets/cancellable-loader.ts";
export { Editor, type EditorOptions, type EditorTheme } from "./components/input/editor.ts";
export { Input } from "./components/input/input.ts";
export { Loader, type LoaderIndicatorOptions } from "./components/widgets/loader.ts";
export { type DefaultTextStyle, Markdown, type MarkdownTheme } from "./components/markdown/markdown.ts";
export {
	type SelectItem,
	SelectList,
	type SelectListLayoutOptions,
	type SelectListTheme,
	type SelectListTruncatePrimaryContext,
} from "./components/widgets/select-list.ts";
export { type SettingItem, SettingsList, type SettingsListTheme } from "./components/widgets/settings-list.ts";
export { Spacer } from "./components/base/spacer.ts";
export { Text } from "./components/base/text.ts";
export { TruncatedText } from "./components/base/truncated-text.ts";
// Editor component interface (for custom editors)
export type { EditorComponent } from "./components/input/editor.ts";
// Fuzzy matching
export { type FuzzyMatch, fuzzyFilter, fuzzyMatch } from "./utils/state/fuzzy.ts";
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
} from "./keyboard/matchers/keybindings.ts";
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
} from "./keyboard/keys/keys.ts";
// Input buffering for batch splitting
export { StdinBuffer, type StdinBufferEventMap, type StdinBufferOptions } from "./keyboard/input/stdin-buffer.ts";
// Terminal interface and implementations
export { ProcessTerminal, type Terminal } from "./engine/terminal/terminal.ts";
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
} from "./engine/tui/tui.ts";
// Utilities
export { truncateToWidth, visibleWidth, wrapTextWithAnsi } from "./utils/text/utils.ts";
