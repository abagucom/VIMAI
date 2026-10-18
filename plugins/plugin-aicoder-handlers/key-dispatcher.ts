import path from 'path';
import fs from 'fs-extra';
import { SidebarCommand } from '../../src/plugins-tool-read/plugins.js';
import { Config } from '../../src/app/app-entry/config.js';
import { InputDispatcher } from '../../src/app/events/input-dispatch.js';
import { getRuntime } from '../../src/session-core/agent-session-runtime.js';
import { ClipboardService } from '../aicoder/services/clipboard.service.js';
import { KeyboardController } from '../aicoder/services/keyboard.controller.js';
import * as constants from '../aicoder/core/aicoder.constants.js';
import { AICoderSelection } from '../plugin-aicoder-selection/selection-range.js';
import { applyRuntimeConfig, parseTokenCount } from './runtime-config.js';
import {
    adjustSelectedOption,
    moveHeaderSection,
    selectModelByIndex,
    selectProviderByIndex,
    toggleMessageMetadata,
    toggleMetadataViewMode,
    toggleModelMenu,
    toggleOptionsMenu,
    toggleProviderMenu,
} from './menu-options.js';

export { parseTokenCount };

export function matchesShortcut(key: any, bindings: string[]): boolean {
    if (InputDispatcher.matchesShortcutBindings(key, bindings)) return true;
    const norm = String(key?.full || '').toLowerCase().replace(/^c-/, 'ctrl+').replace(/^m-/, 'alt+');
    if (norm && bindings.some(b => b.toLowerCase() === norm)) return true;
    const seq = typeof key?.sequence === 'string' ? key.sequence : '';
    return seq.length === 1 && bindings.some(b => b === seq);
}

export function matchesNavigateUp(key: any, bindings: string[], selectionKind?: string): boolean {
    if (selectionKind === 'prompt' && key?.full && key.full.length === 1) return false;
    return matchesShortcut(key, bindings);
}

export function matchesNavigateDown(key: any, bindings: string[], selectionKind?: string): boolean {
    if (selectionKind === 'prompt' && key?.full && key.full.length === 1) return false;
    return matchesShortcut(key, bindings);
}

export function matchesNavigateLeft(key: any, bindings: string[]): boolean { return matchesShortcut(key, bindings); }
export function matchesNavigateRight(key: any, bindings: string[]): boolean { return matchesShortcut(key, bindings); }

export function getAvailableSlashCommands(
    draft: string, supportedBuiltinSlashCommands: any[], promptTemplates: any[], skills: any[],
): Array<{ name: string; description: string }> {
    const text = draft.trimStart();
    if (!text.startsWith('/')) return [];
    const query = text.slice(1).toLowerCase();
    const commandMap = new Map<string, { name: string; description: string }>();
    for (const c of supportedBuiltinSlashCommands) commandMap.set(c.name, { name: c.name, description: c.description });
    for (const t of promptTemplates) commandMap.set(t.name, { name: t.name, description: t.description || (t as any).argumentHint || 'Prompt template' });
    for (const s of skills) commandMap.set(`skill:${s.name}`, { name: `skill:${s.name}`, description: s.description || 'Skill' });
    return [...commandMap.values()].filter(c => c.name.startsWith(query));
}

export function handleHorizontalNavigation(ctx: any, step: 1 | -1, selection: AICoderSelection): SidebarCommand[] | null {
    switch (selection.kind) {
        case 'header': moveHeaderSection(ctx, step); return [];
        case 'provider-item': if (step < 0) { ctx.providerOpen = false; ctx.setCursorRow(0); return []; } return [];
        case 'model-item': if (step < 0) { ctx.modelOpen = false; ctx.setCursorRow(0); return []; } return [];
        case 'option-item': adjustSelectedOption(ctx, step); return [];
        case 'metadata-toggle':
            if ((step > 0 && !ctx.isMessageMetadataOpen(selection.messageIndex)) || (step < 0 && ctx.isMessageMetadataOpen(selection.messageIndex))) {
                toggleMessageMetadata(ctx, selection.messageIndex);
            }
            return [];
        case 'metadata-view-toggle': toggleMetadataViewMode(ctx, selection.messageIndex); return [];
        default: return null;
    }
}

export function handleActionKey(ctx: any, selection: AICoderSelection): SidebarCommand[] | null {
    switch (selection.kind) {
        case 'header':
            if (selection.section === 'provider') { toggleProviderMenu(ctx); return []; }
            toggleModelMenu(ctx); return [];
        case 'provider-item': return selectProviderByIndex(ctx, selection.index);
        case 'model-item': return selectModelByIndex(ctx, selection.index);
        case 'options-toggle': toggleOptionsMenu(ctx); return [];
        case 'option-item':
            if (constants.AICODER_OPTION_DEFINITIONS[selection.index]?.key === 'reset') { ctx.resetOptions(); return []; }
            return null;
        case 'metadata-toggle': toggleMessageMetadata(ctx, selection.messageIndex); return [];
        case 'metadata-view-toggle': toggleMetadataViewMode(ctx, selection.messageIndex); return [];
        case 'slash-command': {
            const cmd = ctx.getAvailableSlashCommands()[selection.index];
            if (cmd) {
                ctx.draft = `/${cmd.name} `;
                ctx.nav.resetCursor(ctx.draft.length, ctx.getRenderedLineCount());
                ctx.selectedSlashCommandIdx = 0;
                ctx.scrollTranscriptToBottom();
            }
            return [];
        }
        case 'tree-item': {
            const node = ctx.treeNodes[selection.index];
            if (node) {
                ctx.treeOpen = false;
                getRuntime().fork(node.id, 'at').then(() => {
                    ctx.messages = ctx.getMessagePath(node.id);
                    ctx.log(`Switched to branch at node ${node.id}`);
                    ctx.scrollTranscriptToBottom();
                    ctx.notifyRender();
                }).catch((err: any) => { ctx.log(`Failed to switch branch: ${err}`); });
            }
            return [];
        }
        default: return null;
    }
}

export function addAttachment(ctx: any): void {
    const preferredOpenFile = ctx.openFiles[ctx.openFiles.length - 1];
    if (preferredOpenFile) { ctx.attachments.push({ path: preferredOpenFile, type: 'file' }); ctx.log(`attached ${ctx.describePath(preferredOpenFile)}`); return; }
    const workspaceRoot = ctx.cwd || process.cwd();
    const preferredPath = path.join(workspaceRoot, 'vimai.toml');
    const attachmentPath = fs.existsSync(preferredPath) ? preferredPath : workspaceRoot;
    ctx.attachments.push({ path: attachmentPath, type: 'context' });
    ctx.log(`attached ${ctx.describePath(attachmentPath)}`);
}

export async function handleKey(ctx: any, ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
    applyRuntimeConfig(ctx, config);
    if (matchesShortcut(key, ctx.runtimeState.attachShortcut)) { addAttachment(ctx); return []; }
    if (ctx.modelOpen && matchesShortcut(key, ctx.runtimeState.refreshShortcut)) {
        try { await ctx.refreshAvailableModels(); return [{ type: 'SetStatus' as any, payload: 'Refreshed available models' }]; }
        catch { return [{ type: 'SetError' as any, payload: 'Unable to refresh models' }]; }
    }
    const totalLines = Math.max(1, ctx.getRenderedLineCount());
    const selection = ctx.currentSelection();
    if (key?.name === 'escape') {
        if (ctx.providerOpen) { ctx.providerOpen = false; ctx.setCursorRow(0, totalLines); return []; }
        if (ctx.modelOpen) { ctx.modelOpen = false; ctx.setCursorRow(0, totalLines); return []; }
        if (ctx.optionsOpen) { ctx.optionsOpen = false; ctx.setCursorRow(ctx.rowIndexFor('options-toggle')); return []; }
    }
    if (matchesNavigateUp(key, ctx.runtimeState.navigateUpShortcut, selection.kind)) { ctx.moveSelectionVertical(-1, totalLines); return []; }
    if (matchesNavigateDown(key, ctx.runtimeState.navigateDownShortcut, selection.kind)) { ctx.moveSelectionVertical(1, totalLines); return []; }
    if (matchesNavigateLeft(key, ctx.runtimeState.navigateLeftShortcut)) { const c = handleHorizontalNavigation(ctx, -1, selection); if (c !== null) return c; }
    if (matchesNavigateRight(key, ctx.runtimeState.navigateRightShortcut)) { const c = handleHorizontalNavigation(ctx, 1, selection); if (c !== null) return c; }
    if (matchesShortcut(key, ctx.runtimeState.menuShortcut) && ctx.optionsOpen && selection.kind === 'option-item') {
        if (constants.AICODER_OPTION_DEFINITIONS[selection.index]?.key !== 'reset') { toggleOptionsMenu(ctx); return []; }
    }
    if (matchesShortcut(key, ctx.runtimeState.menuShortcut) && selection.kind === 'header' && selection.section === 'model' && !ctx.modelOpen) {
        await ctx.openModelMenuWithInstalledModels(); return [];
    }
    if (matchesShortcut(key, ctx.runtimeState.menuShortcut) && selection.kind !== 'prompt') {
        const c = handleActionKey(ctx, selection); if (c !== null) return c;
    }
    if (key?.name === 'tab' && selection.kind === 'prompt') {
        const available = ctx.getAvailableSlashCommands();
        if (available.length > 0) {
            const cmd = available[ctx.selectedSlashCommandIdx] || available[0];
            ctx.draft = `/${cmd.name} `;
            ctx.nav.resetCursor(ctx.draft.length, totalLines);
            ctx.selectedSlashCommandIdx = 0;
            ctx.scrollTranscriptToBottom();
            return [];
        }
    }
    const prevPromptSel = ctx.promptSelectionRange();
    const clipCommands = await ctx.handleClipboardShortcut(key, selection);
    if (clipCommands !== null) return clipCommands;
    const result = KeyboardController.handle(ch, key, { draft: ctx.draft, cursorCol: ctx.nav.getCursorCol(), selectionAnchorCol: ctx.promptSelectionAnchorCol }, { editingEnabled: selection.kind === 'prompt', sendEnabled: selection.kind === 'prompt' }, { send: ctx.runtimeState.sendShortcut, clear: ctx.runtimeState.clearShortcut }, {
        sendMessage: () => ctx.sendMessage(),
        clearMessages: () => { const activeIds = ctx.activeRequestIds(); ctx.messages = ctx.messages.filter((m: any) => typeof m.requestId === 'string' && activeIds.has(m.requestId)); },
        pasteClipboard: async () => { const text = await ClipboardService.readText(); if (text) { ctx.draft = ctx.draft.slice(0, ctx.nav.getCursorCol()) + text + ctx.draft.slice(ctx.nav.getCursorCol()); ctx.nav.resetCursor(ctx.nav.getCursorCol() + text.length, ctx.nav.getCursorRow()); ctx.notifyRender(); } }
    });
    ctx.draft = result.draft; ctx.promptSelectionAnchorCol = result.selectionAnchorCol; ctx.nav.resetCursor(result.cursorCol, ctx.nav.getCursorRow()); ctx.clampTranscriptScroll();
    ctx.log(`[dbg] key=${JSON.stringify(ch)} sel=${selection.kind} editingEnabled=${selection.kind === 'prompt'} draft=${JSON.stringify(ctx.draft)} cursorRow=${ctx.nav.getCursorRow()}`);
    const nextPromptSel = ctx.promptSelectionRange();
    if (nextPromptSel && (!prevPromptSel || prevPromptSel.start !== nextPromptSel.start || prevPromptSel.end !== nextPromptSel.end)) ctx.logPromptSelectionIfPresent();
    return result.commands;
}

