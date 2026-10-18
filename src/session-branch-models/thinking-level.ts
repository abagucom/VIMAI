import type { Model } from "@earendil-works/vimai-ai";
import { clampThinkingLevel as clampModelThinkingLevel, getSupportedThinkingLevels } from "@earendil-works/vimai-ai";
import type { Agent, ExtensionRunner, ThinkingLevel } from "../plugins-tool-view/index.js";
import type { SessionManager } from "../session-storage-io/session-manager.js";
import type { SettingsManager } from "../system-settings/settings-manager.js";
import { DEFAULT_THINKING_LEVEL } from "../system-events/defaults.js";
import { THINKING_LEVELS } from "../session-branch-types/types.js";

export interface ThinkingLevelContext {
	agent: Agent;
	sessionManager: SessionManager;
	settingsManager: SettingsManager;
	extensionRunner: ExtensionRunner;
	emit: (event: any) => void;
}

export function supportsThinking(model: Model<any> | undefined): boolean {
	return !!model?.reasoning;
}

export function getAvailableThinkingLevels(model: Model<any> | undefined): ThinkingLevel[] {
	if (!model) return THINKING_LEVELS;
	return getSupportedThinkingLevels(model) as ThinkingLevel[];
}

export function clampThinkingLevel(model: Model<any> | undefined, level: ThinkingLevel): ThinkingLevel {
	return model ? (clampModelThinkingLevel(model, level) as ThinkingLevel) : "off";
}

export function getThinkingLevelForModelSwitch(
	model: Model<any> | undefined,
	currentLevel: ThinkingLevel,
	settingsManager: SettingsManager,
	explicitLevel?: ThinkingLevel,
): ThinkingLevel {
	if (explicitLevel !== undefined) {
		return explicitLevel;
	}
	if (!supportsThinking(model)) {
		return settingsManager.getDefaultThinkingLevel() ?? DEFAULT_THINKING_LEVEL;
	}
	return currentLevel;
}

export function applySetThinkingLevel(
	ctx: ThinkingLevelContext,
	level: ThinkingLevel,
): void {
	const model = ctx.agent.state.model;
	const availableLevels = getAvailableThinkingLevels(model);
	const effectiveLevel = availableLevels.includes(level) ? level : clampThinkingLevel(model, level);

	const previousLevel = ctx.agent.state.thinkingLevel;
	const isChanging = effectiveLevel !== previousLevel;

	ctx.agent.state.thinkingLevel = effectiveLevel;

	if (isChanging) {
		ctx.sessionManager.appendThinkingLevelChange(effectiveLevel);
		if (supportsThinking(model) || effectiveLevel !== "off") {
			ctx.settingsManager.setDefaultThinkingLevel(effectiveLevel);
		}
		ctx.emit({ type: "thinking_level_changed", level: effectiveLevel });
		void ctx.extensionRunner.emit({
			type: "thinking_level_select",
			level: effectiveLevel,
			previousLevel,
		});
	}
}

export function cycleThinkingLevel(
	ctx: ThinkingLevelContext,
): ThinkingLevel | undefined {
	const model = ctx.agent.state.model;
	if (!supportsThinking(model)) return undefined;

	const levels = getAvailableThinkingLevels(model);
	const currentIndex = levels.indexOf(ctx.agent.state.thinkingLevel);
	const nextIndex = (currentIndex + 1) % levels.length;
	const nextLevel = levels[nextIndex];

	applySetThinkingLevel(ctx, nextLevel);
	return nextLevel;
}

