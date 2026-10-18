import type { ModelRegistry } from "./model-registry.js";
import type { Model, ThinkingLevel } from "../system-layout/messages.js";

export interface FindInitialModelOptions {
	scopedModels?: any[];
	isContinuing?: boolean;
	defaultProvider?: string;
	defaultModelId?: string;
	defaultThinkingLevel?: ThinkingLevel;
	modelRegistry: ModelRegistry;
}

export interface FindInitialModelResult {
	model?: Model<any>;
	thinkingLevel?: ThinkingLevel;
}

export async function findInitialModel(options: FindInitialModelOptions): Promise<FindInitialModelResult> {
	let model: Model<any> | undefined;
	if (options.defaultProvider && options.defaultModelId) {
		model = options.modelRegistry.getModel(options.defaultProvider, options.defaultModelId);
	}
	if (!model) {
		const available = options.modelRegistry.getAllModels();
		model = available[0];
	}
	return { model, thinkingLevel: options.defaultThinkingLevel ?? "off" as ThinkingLevel };
}
