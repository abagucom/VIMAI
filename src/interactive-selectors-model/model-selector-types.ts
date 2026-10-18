import { type Model, modelsAreEqual } from "../system-layout/messages.js";
import { theme } from "../interactive-theme-color/theme.js";
import { keyHint } from "../modes/interactive-ui/renderers/keybinding-hints.js";

export interface ModelItem {
	provider: string;
	id: string;
	model: Model<any>;
}

export interface ScopedModelItem {
	model: Model<any>;
	thinkingLevel?: string;
}

export type ModelScope = "all" | "scoped";

export function sortModels(models: ModelItem[], currentModel?: Model<any>): ModelItem[] {
	const sorted = [...models];
	sorted.sort((a, b) => {
		const aIsCurrent = modelsAreEqual(currentModel, a.model);
		const bIsCurrent = modelsAreEqual(currentModel, b.model);
		if (aIsCurrent && !bIsCurrent) return -1;
		if (!aIsCurrent && bIsCurrent) return 1;
		return a.provider.localeCompare(b.provider);
	});
	return sorted;
}

export function getScopeText(scope: ModelScope): string {
	const allText = scope === "all" ? theme.fg("accent", "all") : theme.fg("muted", "all");
	const scopedText = scope === "scoped" ? theme.fg("accent", "scoped") : theme.fg("muted", "scoped");
	return `${theme.fg("muted", "Scope: ")}${allText}${theme.fg("muted", " | ")}${scopedText}`;
}

export function getScopeHintText(): string {
	return keyHint("tui.input.tab", "scope") + theme.fg("muted", " (all/scoped)");
}

export function formatModelItemLine(item: ModelItem, isSelected: boolean, isCurrent: boolean): string {
	const providerBadge = theme.fg("muted", `[${item.provider}]`);
	const checkmark = isCurrent ? theme.fg("success", " ✓") : "";
	if (isSelected) {
		const prefix = theme.fg("accent", "→ ");
		return `${prefix + theme.fg("accent", item.id)} ${providerBadge}${checkmark}`;
	}
	return `  ${item.id} ${providerBadge}${checkmark}`;
}
