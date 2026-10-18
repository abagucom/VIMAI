import { ClipboardService } from '../aicoder/services/clipboard.service.js';
import { executeCompaction, getRuntime } from '../../src/session-core/agent-session-runtime.js';
import {
    AICODER_FORK_USAGE,
    AICODER_NO_ASSISTANT_COPY,
    AICODER_QUIT_HINT,
    AICODER_SUPPORTED_SLASH_COMMAND_NAMES,
    parseSlashCommand,
} from './session-file-helpers.js';
import {
    handleChangelog,
    handleLoginLogout,
    handleScopedModels,
    handleSessionCommands,
} from './slash-command-handlers.js';

export interface SlashCommandContext {
    cwd: string;
    modelRegistry: any;
    authStorage: any;
    availableModels: string[];
    selectedModelIdx: number;
    userSelectedModel: boolean;
    options: any;
    runtimeState: any;
    messages: any[];
    messageTree: Record<string, any>;
    treeOpen: boolean;
    treeNodes: any[];
    selectedTreeIdx: number;
    appendSystemMessage: (content: string) => void;
    refreshAvailableModels: () => Promise<void>;
    openOptionsMenu: () => void;
    openModelMenuWithInstalledModels: () => Promise<void>;
    resetComposerState: () => void;
    notifyRender: () => void;
    log: (msg: string) => void;
    logTextInteraction: (action: string, scope: any, text: string) => void;
    describePath: (target: string) => string;
    selectedModel: () => string;
    updateTreeNodes: () => void;
    currentLeafId: () => string;
    rebuildMessagesFromHistorySnapshot: () => void;
    configureRuntimeResources: () => void;
    getMessagePath: (headId: string) => any[];
    rowIndexFor: (kind: any, index?: number) => number;
    setCursorRow: (row: number) => void;
    generateId: () => string;
}

export async function executeSlashCommand(ctx: SlashCommandContext, draftText: string): Promise<boolean> {
    if (!draftText.startsWith('/')) return false;
    const { name, argsText } = parseSlashCommand(draftText);
    if (!AICODER_SUPPORTED_SLASH_COMMAND_NAMES.has(name)) return false;
    ctx.resetComposerState();
    ctx.notifyRender();
    try {
        switch (name) {
            case 'settings':
                ctx.openOptionsMenu();
                ctx.setCursorRow(ctx.rowIndexFor('options-toggle'));
                ctx.notifyRender();
                return true;
            case 'model':
                await ctx.openModelMenuWithInstalledModels();
                return true;
            case 'scoped-models':
                await handleScopedModels(ctx, argsText);
                return true;
            case 'copy': {
                const last = [...ctx.messages].reverse().find(m => m.role === 'assistant' && m.content.trim().length > 0);
                if (!last) { ctx.appendSystemMessage(AICODER_NO_ASSISTANT_COPY); return true; }
                await ClipboardService.writeText(last.content);
                ctx.logTextInteraction('copied', 'transcript', last.content);
                ctx.appendSystemMessage('Copied the last assistant response to the clipboard.');
                return true;
            }
            case 'login':
                await handleLoginLogout(ctx, true, argsText);
                return true;
            case 'logout':
                await handleLoginLogout(ctx, false, argsText);
                return true;
            case 'name':
            case 'session':
            case 'export':
            case 'import':
            case 'resume':
                await handleSessionCommands(ctx, name, argsText);
                return true;
            case 'changelog':
                await handleChangelog(ctx, argsText);
                return true;
            case 'hotkeys':
                ctx.appendSystemMessage(['Hotkeys', `Send: ${ctx.runtimeState.sendShortcut.join(', ')}`, `Clear: ${ctx.runtimeState.clearShortcut.join(', ')}`, `Attach: ${ctx.runtimeState.attachShortcut.join(', ')}`, `Refresh models: ${ctx.runtimeState.refreshShortcut.join(', ')}`, `Navigate up: ${ctx.runtimeState.navigateUpShortcut.join(', ')}`, `Navigate down: ${ctx.runtimeState.navigateDownShortcut.join(', ')}`, `Navigate left: ${ctx.runtimeState.navigateLeftShortcut.join(', ')}`, `Navigate right: ${ctx.runtimeState.navigateRightShortcut.join(', ')}`, `Menu/action: ${ctx.runtimeState.menuShortcut.join(', ')}`, 'Type / in the composer to browse slash commands.'].join('\n'));
                return true;
            case 'fork':
                if (!argsText) { ctx.appendSystemMessage(AICODER_FORK_USAGE); return true; }
                if (!ctx.messageTree[argsText]) { ctx.appendSystemMessage(`Node ${argsText} not found.`); return true; }
                await getRuntime().fork(argsText);
                ctx.messages = ctx.getMessagePath(argsText);
                ctx.log(`Forked conversation from node ${argsText}`);
                ctx.notifyRender();
                return true;
            case 'new':
                await getRuntime().newSession();
                ctx.messages = [];
                ctx.messageTree = {};
                ctx.log('Started new session');
                ctx.notifyRender();
                return true;
            case 'tree':
                ctx.treeOpen = !ctx.treeOpen;
                if (ctx.treeOpen) {
                    ctx.updateTreeNodes();
                    ctx.selectedTreeIdx = Math.max(0, ctx.treeNodes.findIndex(n => n.id === ctx.currentLeafId()));
                }
                ctx.notifyRender();
                return true;
            case 'clone':
                await getRuntime().fork(ctx.currentLeafId(), 'at');
                ctx.log('Cloned current session');
                ctx.notifyRender();
                return true;
            case 'compact':
                ctx.log('Manually triggering context compaction...');
                if (!ctx.options.compaction) { ctx.appendSystemMessage('Compaction settings are not configured.'); return true; }
                executeCompaction(ctx.options.compaction.enabled, ctx.options.compaction.reserveTokens, ctx.options.compaction.keepRecentTokens, ctx.options.num_ctx, ctx.runtimeState.endpoint, ctx.selectedModel(), true)
                    .catch((err: any) => { ctx.log(`Failed to compact session: ${err}`); ctx.appendSystemMessage(`Compaction failed: ${String(err)}`); });
                return true;
            case 'reload':
                ctx.modelRegistry.refresh();
                ctx.configureRuntimeResources();
                await ctx.refreshAvailableModels();
                ctx.appendSystemMessage('Reloaded models, skills, and prompt templates.');
                ctx.log('reloaded runtime resources');
                return true;
            case 'quit':
                ctx.appendSystemMessage(AICODER_QUIT_HINT);
                return true;
            default:
                return false;
        }
    } catch (error) {
        const err = error instanceof Error ? error.message : String(error);
        ctx.log(`command /${name} failed: ${err}`);
        ctx.appendSystemMessage(`/${name} failed: ${err}`);
        return true;
    }
}
