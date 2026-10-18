import { SidebarCommand } from '../../src/plugins-tool-read/plugins.js';
import { ClipboardService } from '../aicoder/services/clipboard.service.js';
import * as constants from '../aicoder/core/aicoder.constants.js';
import { AICoderSelection } from './selection-range.js';

export interface ClipboardContext {
    selectedPromptText: () => string | null;
    selectedTranscriptText: () => string | null;
    replacePromptSelection: (replacement: string) => void;
    selectAllPrompt: () => void;
    selectAllTranscript: () => void;
    hasTranscriptSelection: () => boolean;
    selectionTargetsTranscript: (selection: AICoderSelection) => boolean;
    logTextInteraction: (action: string, scope: 'prompt' | 'transcript', text: string) => void;
    matchesShortcut: (key: any, bindings: string[]) => boolean;
}

export async function copyPrompt(ctx: ClipboardContext): Promise<SidebarCommand[]> {
    const text = ctx.selectedPromptText();
    if (!text) {
        return [];
    }

    try {
        await ClipboardService.writeText(text);
        ctx.logTextInteraction('copied', 'prompt', text);
        return [];
    } catch (error) {
        return [{ type: 'SetError' as any, payload: `${constants.AICODER_CLIPBOARD_COPY_ERROR_PREFIX}${String(error)}` }];
    }
}

export async function copyTranscript(ctx: ClipboardContext): Promise<SidebarCommand[]> {
    const text = ctx.selectedTranscriptText();
    if (!text) {
        return [];
    }

    try {
        await ClipboardService.writeText(text);
        ctx.logTextInteraction('copied', 'transcript', text);
        return [];
    } catch (error) {
        return [{ type: 'SetError' as any, payload: `${constants.AICODER_CLIPBOARD_COPY_ERROR_PREFIX}${String(error)}` }];
    }
}

export async function cutPrompt(ctx: ClipboardContext): Promise<SidebarCommand[]> {
    const text = ctx.selectedPromptText();
    if (!text) {
        return [];
    }

    try {
        await ClipboardService.writeText(text);
        ctx.replacePromptSelection('');
        ctx.logTextInteraction('cut', 'prompt', text);
        return [];
    } catch (error) {
        return [{ type: 'SetError' as any, payload: `${constants.AICODER_CLIPBOARD_CUT_ERROR_PREFIX}${String(error)}` }];
    }
}

export async function pastePrompt(ctx: ClipboardContext): Promise<SidebarCommand[]> {
    try {
        const text = await ClipboardService.readText();
        if (!text) {
            return [];
        }

        ctx.replacePromptSelection(text);
        ctx.logTextInteraction('pasted', 'prompt', text);
        return [];
    } catch (error) {
        return [{ type: 'SetError' as any, payload: `${constants.AICODER_CLIPBOARD_PASTE_ERROR_PREFIX}${String(error)}` }];
    }
}

export async function handleClipboardShortcut(
    key: any,
    selection: AICoderSelection,
    ctx: ClipboardContext,
): Promise<SidebarCommand[] | null> {
    const promptSelected = selection.kind === 'prompt';
    const transcriptSelected = ctx.hasTranscriptSelection() || ctx.selectionTargetsTranscript(selection);

    if (ctx.matchesShortcut(key, constants.AICODER_SELECT_ALL_SHORTCUTS)) {
        if (promptSelected) {
            ctx.selectAllPrompt();
            return [];
        }

        if (transcriptSelected) {
            ctx.selectAllTranscript();
        }

        return [];
    }

    if (ctx.matchesShortcut(key, constants.AICODER_COPY_SHORTCUTS)) {
        if (promptSelected) {
            return await copyPrompt(ctx);
        }

        if (transcriptSelected) {
            return await copyTranscript(ctx);
        }

        return [];
    }

    if (ctx.matchesShortcut(key, constants.AICODER_CUT_SHORTCUTS)) {
        return promptSelected ? await cutPrompt(ctx) : [];
    }

    if (ctx.matchesShortcut(key, constants.AICODER_PASTE_SHORTCUTS)) {
        return promptSelected ? await pastePrompt(ctx) : [];
    }

    return null;
}

