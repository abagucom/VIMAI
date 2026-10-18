import fs from 'fs-extra';
import path from 'path';
import { getHistorySnapshot, getRuntime } from '../../src/session-core/agent-session-runtime.js';
import {
    AICODER_CHANGELOG_FILE_LIMIT,
    AICODER_CHANGELOG_LINE_LIMIT,
    AICODER_IMPORT_USAGE,
    AICODER_LOGIN_USAGE,
    AICODER_LOGOUT_USAGE,
    AICODER_RECENT_SESSION_LIMIT,
    AICODER_RESUME_USAGE,
    AICODER_SCOPED_MODELS_USAGE,
    extractUnreleasedChangelogLines,
    listRecentSessionFiles,
    parseCommandArgs,
    resolveSlashCommandPath,
    writeTemporarySessionFile,
} from './session-file-helpers.js';

export function getKnownProviderIds(modelRegistry: any): string[] {
    const providers = new Set<string>();
    for (const model of modelRegistry.getAll()) {
        providers.add(model.provider.toLowerCase());
    }
    providers.add('ollama');
    return [...providers].sort((left, right) => left.localeCompare(right));
}

export function resolveProviderId(rawProvider: string, modelRegistry: any): string {
    const normalizedProvider = rawProvider.trim().toLowerCase();
    const knownProviders = getKnownProviderIds(modelRegistry);
    const match = knownProviders.find(provider => provider.toLowerCase() === normalizedProvider);
    return match ?? normalizedProvider;
}

export async function handleScopedModels(ctx: any, argsText: string): Promise<void> {
    const requestedModels = parseCommandArgs(argsText).map(m => m.trim()).filter(Boolean);
    if (requestedModels.length === 0) {
        ctx.appendSystemMessage(`${AICODER_SCOPED_MODELS_USAGE}\nScoped models: ${ctx.availableModels.join(', ')}`);
        return;
    }
    if (requestedModels.length === 1 && ['reset', 'all'].includes(requestedModels[0].toLowerCase())) {
        ctx.userSelectedModel = false;
        await ctx.refreshAvailableModels();
        ctx.appendSystemMessage('Model scope reset to all available models.');
        return;
    }
    const knownLookup = new Map<string, string>();
    for (const model of ctx.modelRegistry.getAll()) {
        knownLookup.set(model.id.toLowerCase(), model.id);
    }
    for (const model of ctx.availableModels) {
        knownLookup.set(model.toLowerCase(), model);
    }
    const scopedModels = Array.from(new Set(
        requestedModels.map(m => knownLookup.get(m.toLowerCase())).filter((m): m is string => typeof m === 'string')
    ));
    if (scopedModels.length === 0) {
        ctx.appendSystemMessage(`${AICODER_SCOPED_MODELS_USAGE}\nNone of the requested models are available.`);
        return;
    }
    const prevModel = ctx.selectedModel();
    ctx.availableModels = scopedModels;
    const retainedIndex = ctx.availableModels.indexOf(prevModel);
    ctx.selectedModelIdx = retainedIndex === -1 ? 0 : retainedIndex;
    ctx.userSelectedModel = retainedIndex !== -1;
    const unknown = requestedModels.filter(m => !knownLookup.has(m.toLowerCase()));
    const lines = [`Scoped models updated: ${ctx.availableModels.join(', ')}`, `Active model: ${ctx.selectedModel()}`];
    if (unknown.length > 0) lines.push(`Ignored unknown models: ${unknown.join(', ')}`);
    ctx.appendSystemMessage(lines.join('\n'));
}

export async function handleLoginLogout(ctx: any, isLogin: boolean, argsText: string): Promise<void> {
    const [rawProvider, apiKey] = parseCommandArgs(argsText);
    const knownProviders = getKnownProviderIds(ctx.modelRegistry);
    if (isLogin) {
        if (!rawProvider || !apiKey) {
            ctx.appendSystemMessage(`${AICODER_LOGIN_USAGE}\nKnown providers: ${knownProviders.join(', ') || '(none detected)'}`);
            return;
        }
        const provider = resolveProviderId(rawProvider, ctx.modelRegistry);
        ctx.authStorage.setRuntimeApiKey(provider, apiKey);
        ctx.modelRegistry.refresh();
        await ctx.refreshAvailableModels();
        ctx.appendSystemMessage(`Configured runtime auth for provider "${provider}".`);
        ctx.log(`configured runtime auth for provider ${provider}`);
        return;
    }
    if (!rawProvider) {
        for (const provider of knownProviders) ctx.authStorage.removeRuntimeApiKey(provider);
        ctx.modelRegistry.refresh();
        await ctx.refreshAvailableModels();
        ctx.appendSystemMessage(`${AICODER_LOGOUT_USAGE}\nCleared runtime auth overrides for known providers.`);
        ctx.log('cleared runtime auth overrides');
        return;
    }
    const provider = resolveProviderId(rawProvider, ctx.modelRegistry);
    ctx.authStorage.removeRuntimeApiKey(provider);
    if (ctx.authStorage.has(provider)) ctx.authStorage.remove(provider);
    ctx.modelRegistry.refresh();
    await ctx.refreshAvailableModels();
    ctx.appendSystemMessage(`Removed auth for provider "${provider}".`);
    ctx.log(`removed auth for provider ${provider}`);
}

export async function handleChangelog(ctx: any, argsText: string): Promise<void> {
    const [rawFilter] = parseCommandArgs(argsText);
    const root = ctx.cwd || process.cwd();
    const changelogFiles: string[] = [];
    const rootChangelog = path.join(root, 'CHANGELOG.md');
    if (await fs.pathExists(rootChangelog)) changelogFiles.push(rootChangelog);
    const packagesPath = path.join(root, 'packages');
    if (await fs.pathExists(packagesPath)) {
        for (const pkg of await fs.readdir(packagesPath)) {
            const p = path.join(packagesPath, pkg, 'CHANGELOG.md');
            if (await fs.pathExists(p)) changelogFiles.push(p);
        }
    }
    if (changelogFiles.length === 0) {
        ctx.appendSystemMessage('No CHANGELOG.md files were found in the current workspace.');
        return;
    }
    const normFilter = rawFilter?.trim().toLowerCase();
    const filtered = normFilter ? changelogFiles.filter(f => f.toLowerCase().includes(normFilter)) : changelogFiles;
    if (filtered.length === 0) {
        ctx.appendSystemMessage(`No changelog files matched "${rawFilter}".`);
        return;
    }
    const lines = ['Changelog (Unreleased)'];
    let count = 0;
    for (const f of filtered.slice(0, AICODER_CHANGELOG_FILE_LIMIT)) {
        const unreleased = extractUnreleasedChangelogLines(await fs.readFile(f, 'utf-8')).slice(0, AICODER_CHANGELOG_LINE_LIMIT);
        if (unreleased.length === 0) continue;
        lines.push(path.relative(root, f) || path.basename(f));
        for (const l of unreleased) lines.push(`  ${l}`);
        count++;
    }
    if (count === 0) {
        ctx.appendSystemMessage('No [Unreleased] changelog entries were found in the selected files.');
        return;
    }
    if (filtered.length > AICODER_CHANGELOG_FILE_LIMIT) {
        lines.push(`Showing first ${AICODER_CHANGELOG_FILE_LIMIT} changelog files. Use /changelog <filter> to narrow.`);
    }
    ctx.appendSystemMessage(lines.join('\n'));
}

export async function handleSessionCommands(ctx: any, name: string, argsText: string): Promise<void> {
    const runtime = getRuntime();
    if (name === 'name') {
        if (!argsText) {
            ctx.appendSystemMessage(`Session name: ${runtime.sessionManager.getSessionName() ?? '(unnamed)'}`);
            return;
        }
        runtime.sessionManager.appendSessionInfo(argsText);
        ctx.appendSystemMessage(`Session name set to: ${argsText}`);
        return;
    }
    if (name === 'session') {
        const snap = getHistorySnapshot();
        const sm = runtime.sessionManager;
        const h = sm.getHeader();
        const l = ['Session Info', `Name: ${sm.getSessionName() ?? '(unnamed)'}`, `Turns: ${snap.items.length}`,
            `Summary: ${snap.summary ? 'present' : 'none'}`, `Cwd: ${sm.getCwd()}`, `File: ${sm.getSessionFile() ?? '(in memory)'}`];
        if (h?.parentSession) l.push(`Parent: ${h.parentSession}`);
        ctx.appendSystemMessage(l.join('\n'));
        return;
    }
    if (name === 'export') {
        const [rawTarget] = parseCommandArgs(argsText);
        let srcFile = runtime.sessionManager.getSessionFile();
        if (!srcFile || !fs.existsSync(srcFile)) srcFile = await writeTemporarySessionFile(ctx.cwd, runtime.sessionManager, ctx.generateId);
        const defOut = path.join(ctx.cwd || process.cwd(), `${path.basename(srcFile, '.jsonl')}.jsonl`);
        const out = rawTarget ? resolveSlashCommandPath(ctx.cwd, rawTarget) : defOut;
        await fs.ensureDir(path.dirname(out));
        if (out.endsWith('.html')) {
            const sm = runtime.sessionManager;
            const sessionData = {
                header: sm.getHeader(),
                entries: sm.getEntries(),
                leafId: sm.getLeafId(),
            };
            const sessionDataBase64 = Buffer.from(JSON.stringify(sessionData)).toString('base64');
            const html = `<!DOCTYPE html>\n<html>\n<head><meta charset="utf-8"><title>VIMAI Session Export</title></head>\n<body>\n<script id="session-data" type="application/json">${sessionDataBase64}</script>\n</body>\n</html>`;
            await fs.writeFile(out, html, 'utf8');
        } else {
            if (path.resolve(out) !== path.resolve(srcFile)) await fs.copy(srcFile, out);
        }
        ctx.log(`exported session to ${ctx.describePath(out)}`);
        ctx.appendSystemMessage(`Exported session to ${out}`);
        return;
    }
    if (name === 'import') {
        const [rawSrc] = parseCommandArgs(argsText);
        if (!rawSrc) { ctx.appendSystemMessage(AICODER_IMPORT_USAGE); return; }
        const src = resolveSlashCommandPath(ctx.cwd, rawSrc);
        await runtime.importFromJsonl(src);
        ctx.cwd = runtime.cwd;
        ctx.rebuildMessagesFromHistorySnapshot();
        ctx.appendSystemMessage(`Imported session from ${src}`);
        ctx.log(`imported session from ${ctx.describePath(src)}`);
        return;
    }
    if (name === 'resume') {
        const [rawSession] = parseCommandArgs(argsText);
        if (!rawSession) {
            const recent = await listRecentSessionFiles(runtime.sessionManager, AICODER_RECENT_SESSION_LIMIT);
            if (recent.length === 0) { ctx.appendSystemMessage(`${AICODER_RESUME_USAGE}\nNo recent session files were found.`); return; }
            ctx.appendSystemMessage([AICODER_RESUME_USAGE, 'Recent sessions:', ...recent.map(r => `- ${r}`)].join('\n'));
            return;
        }
        const sessionPath = resolveSlashCommandPath(ctx.cwd, rawSession);
        await runtime.switchSession(sessionPath);
        ctx.cwd = runtime.cwd;
        ctx.rebuildMessagesFromHistorySnapshot();
        ctx.appendSystemMessage(`Resumed session ${sessionPath}`);
        ctx.log(`resumed session ${ctx.describePath(sessionPath)}`);
    }
}

