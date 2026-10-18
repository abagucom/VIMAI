import fs from 'fs-extra';
import path from 'path';
import { pluginLogPath } from '../../src/plugins-tool-read/plugins.js';
import * as constants from '../aicoder/core/aicoder.constants.js';

export function hasAwaitingResponses(ctx: any): boolean {
    return ctx?.messages ? ctx.messages.some((m: any) => m.pending && m.awaitingResponse) : false;
}

export function stopProgressUpdatesIfIdle(ctx: any): void {
    if (!ctx || hasAwaitingResponses(ctx) || !ctx.progressTimer) {
        return;
    }
    clearInterval(ctx.progressTimer);
    ctx.progressTimer = null;
}

export function startProgressUpdates(ctx: any): void {
    if (!ctx || ctx.progressTimer || !hasAwaitingResponses(ctx)) {
        return;
    }
    ctx.progressTimer = setInterval(() => {
        let updated = false;
        ctx.messages = ctx.messages.map((m: any) => {
            if (!m.pending || !m.awaitingResponse) {
                return m;
            }
            updated = true;
            return {
                ...m,
                pendingStatusFrame: ((m.pendingStatusFrame ?? 0) + 1) % constants.AICODER_PROGRESS_FRAMES.length,
            };
        });
        if (updated) {
            ctx.notifyRender();
            return;
        }
        stopProgressUpdatesIfIdle(ctx);
    }, constants.AICODER_PROGRESS_INTERVAL_MS);
    ctx.progressTimer.unref?.();
}

export function ensureLogDirectory(ctx: any): Promise<void> {
    if (!ctx.logDirectoryReady) {
        ctx.logDirectoryReady = fs.ensureDir(path.dirname(pluginLogPath(ctx.id)));
    }
    return ctx.logDirectoryReady;
}

export function queueLogWrite(ctx: any, line: string): void {
    const logPath = pluginLogPath(ctx.id);
    ctx.pendingLogWrites = ctx.pendingLogWrites.then(async () => {
        await ensureLogDirectory(ctx);
        await fs.appendFile(logPath, line);
    });
}

export function appendStreamingLog(ctx: any, requestId: string, kind: 'thinking' | 'assistant', text: string): void {
    if (!text) {
        return;
    }
    const prefix = kind === 'thinking' ? 'thinking> ' : 'assistant> ';
    queueLogWrite(ctx, `${new Date().toISOString()} [${requestId}] ${prefix}${text}\n`);
}

export function flushPendingLogWrites(ctx: any): Promise<void> {
    return ctx.pendingLogWrites;
}

