import { Config } from '../../src/app/app-entry/config.js';
import { AICoderOptions } from '../aicoder/core/aicoder.types.js';

export function parseTokenCount(tokenCount: string): number {
    if (tokenCount === 'lowest') {
        return 512;
    }

    const parsed = Number.parseInt(tokenCount, 10);
    return Number.isFinite(parsed) && parsed > 0 ? parsed : 2048;
}

export function createDefaultOptions(numCtx: number): AICoderOptions {
    return {
        temperature: 0.7,
        top_p: 0.9,
        top_k: 40,
        num_ctx: numCtx,
        repeat_penalty: 1.1,
        steeringMode: 'all',
        compaction: {
            enabled: true,
            reserveTokens: 16384,
            keepRecentTokens: 20000,
        },
    };
}

export async function refreshAvailableModels(ctx: any): Promise<void> {
    try {
        const models = await ctx.service.listModels(ctx.runtimeState.endpoint);
        if (models.length === 0) {
            ctx.log('model refresh returned no models');
            return;
        }

        const selectedModel = ctx.selectedModel();
        ctx.availableModels = Array.from(new Set(models));
        const preferredModel = ctx.userSelectedModel ? selectedModel : ctx.runtimeState.model;
        const preferredIndex = ctx.availableModels.indexOf(preferredModel);
        ctx.selectedModelIdx = preferredIndex === -1 ? 0 : preferredIndex;
        ctx.log(`loaded ${models.length} models from ${ctx.runtimeState.endpoint}`);
    } catch {
        if (ctx.availableModels.length === 0) {
            ctx.availableModels = [ctx.runtimeState.model];
            ctx.selectedModelIdx = 0;
        }
        ctx.log(`model refresh failed for ${ctx.runtimeState.endpoint}`);
    }
}

export function applyRuntimeConfig(ctx: any, config?: Partial<Config>): void {
    const aicoderConfig = config?.aicoder;
    if (!aicoderConfig) {
        if (!ctx.hasAppliedConfig) {
            ctx.metadataParsed = ctx.runtimeState.defaultShowMode.toLowerCase() !== 'raw';
            ctx.hasAppliedConfig = true;
        }
        return;
    }

    const previousConfiguredModel = ctx.runtimeState.model;
    const nextTokenCount = parseTokenCount(aicoderConfig.token_count);
    const previousDefaultOptions = ctx.defaultOptions;

    ctx.runtimeState = {
        endpoint: aicoderConfig.endpoint,
        model: aicoderConfig.model,
        useThinkingModel: aicoderConfig.use_thinking_model,
        noOfParallelRequests: Math.max(1, aicoderConfig.no_of_parallel_requests),
        navigateUpShortcut: [...aicoderConfig.navigate_up_shortcut],
        navigateDownShortcut: [...aicoderConfig.navigate_down_shortcut],
        navigateLeftShortcut: [...aicoderConfig.navigate_left_shortcut],
        navigateRightShortcut: [...aicoderConfig.navigate_right_shortcut],
        sendShortcut: [...aicoderConfig.send_shortcut],
        clearShortcut: [...aicoderConfig.clear_shortcut],
        menuShortcut: [...aicoderConfig.menu_shortcut],
        attachShortcut: [...aicoderConfig.attach_shortcut],
        refreshShortcut: [...aicoderConfig.refresh_shortcut],
        summaryTriggerPercent: aicoderConfig.summary_trigger_percent,
        outputBufferPercent: aicoderConfig.output_buffer_percent,
        summaryPercent: aicoderConfig.summary_percent,
        defaultShowMode: aicoderConfig.default_show_mode,
    };

    ctx.service.setEndpoint(ctx.runtimeState.endpoint);
    ctx.defaultOptions = createDefaultOptions(nextTokenCount);

    if (ctx.availableModels.length === 0 || (ctx.availableModels.length === 1 && ctx.availableModels[0] === previousConfiguredModel)) {
        ctx.availableModels = [ctx.runtimeState.model];
    }

    if (!ctx.hasAppliedConfig) {
        ctx.metadataParsed = ctx.runtimeState.defaultShowMode.toLowerCase() !== 'raw';
        ctx.resetOptions();
    } else if (ctx.options.num_ctx === previousDefaultOptions.num_ctx) {
        ctx.options = {
            ...ctx.options,
            num_ctx: ctx.defaultOptions.num_ctx,
        };
    }

    if (!ctx.userSelectedModel || previousConfiguredModel !== ctx.runtimeState.model) {
        ctx.selectedModelIdx = Math.max(0, ctx.availableModels.indexOf(ctx.runtimeState.model));
    }

    if (ctx.selectedModelIdx >= ctx.availableModels.length) {
        ctx.selectedModelIdx = 0;
    }

    ctx.hasAppliedConfig = true;

    if (ctx.promptQueue.length > 0 && ctx.activeRequests < ctx.runtimeState.noOfParallelRequests) {
        ctx.dispatchQueuedPrompts();
    }
}

