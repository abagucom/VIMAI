import fs from 'fs-extra';
import path from 'path';
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
const { readClipboardTextMock, copyToClipboardMock } = vi.hoisted(() => ({
    readClipboardTextMock: vi.fn(),
    copyToClipboardMock: vi.fn(),
}));

vi.mock( '../../../../src/utils/system/clipboard/clipboard.js', () => ({
    readClipboardText: readClipboardTextMock,
    copyToClipboard: copyToClipboardMock,
}));

import { AICoderPlugin } from '../../../../plugins/aicoder/core/aicoder.plugin.js';
import { AICoderService } from '../../../../plugins/aicoder/core/aicoder.service.js';
import { AICODER_OPTION_DEFINITIONS, AICODER_ROW_MARKER_WIDTH } from '../../../../plugins/aicoder/core/aicoder.constants.js';
import {
    clearHistoryStoreForTest,
    getHistorySnapshot,
} from '../../../../plugins/history-memory/history-memory.plugin.js';
import { getRuntime } from '../../../../src/core/session/history-memory/history-memory.js';
import { createSyntheticSourceInfo } from '../../../../src/core/system/services/diagnostics/part1/source-info.js';

vi.mock( '../../../../plugins/aicoder/core/aicoder.service.js', () => {
    const mockService = {
        chat: vi.fn(),
        listModels: vi.fn().mockResolvedValue(['qwen3.5:9b', 'deepseek-r1']),
        setEndpoint: vi.fn(),
    };
    return {
        AICoderService: vi.fn().mockImplementation(function () {
            return mockService;
        })
    };
});

describe('AICoderPlugin Full Maturity', () => {
    let plugin: AICoderPlugin;
    let mockService: any;
    let renderSpy = vi.fn();
    const logPath = path.join(process.cwd(), 'temp', 'aicoder.log');
    let createdSessionFiles: string[] = [];
    const buildConfig = (overrides: Partial<any> = {}) => ({
        aicoder: {
            endpoint: 'http://127.0.0.1:11434/api/generate',
            model: 'qwen3.5:9b',
            use_thinking_model: true,
            token_count: '32768',
            no_of_parallel_requests: 1,
            navigate_up_shortcut: ['up'],
            navigate_down_shortcut: ['down'],
            navigate_left_shortcut: ['left'],
            navigate_right_shortcut: ['right'],
            send_shortcut: ['enter'],
            clear_shortcut: ['ctrl+l'],
            menu_shortcut: ['space', 'enter'],
            attach_shortcut: ['@'],
            refresh_shortcut: ['ctrl+r'],
            summary_trigger_percent: 0.8,
            output_buffer_percent: 0.5,
            summary_percent: 0.2,
            default_show_mode: 'parsed',
            ...overrides,
        },
        shortcuts: {
            nav_up: ['k', 'up'],
            nav_down: ['j', 'down'],
            nav_left: ['h', 'left'],
            nav_right: ['l', 'right'],
        },
    });

    const createSessionFile = async (request: string, response: string, name?: string): Promise<string> => {
        const timestamp = new Date().toISOString();
        const sessionFile = path.join(process.cwd(), 'temp', `aicoder-session-${Date.now()}-${Math.random().toString(36).slice(2)}.jsonl`);
        const sessionHeader = {
            type: 'session',
            version: 3,
            id: `session-${Math.random().toString(36).slice(2, 10)}`,
            timestamp,
            cwd: process.cwd(),
        };
        const sessionEntries = [
            JSON.stringify(sessionHeader),
            ...(name ? [JSON.stringify({
                type: 'session_info',
                id: `info-${Math.random().toString(36).slice(2, 10)}`,
                parentId: null,
                timestamp,
                name,
            })] : []),
            JSON.stringify({
                type: 'message',
                id: `msg-${Math.random().toString(36).slice(2, 10)}`,
                parentId: null,
                timestamp,
                message: { request, response },
            }),
        ].join('\n') + '\n';

        createdSessionFiles.push(sessionFile);
        await fs.outputFile(sessionFile, sessionEntries);
        return sessionFile;
    };

    beforeEach(async () => {
        vi.clearAllMocks();
        clearHistoryStoreForTest();
        await fs.remove(logPath);
        createdSessionFiles = [];
        renderSpy = vi.fn();
        // Get the mock instance
        mockService = (new AICoderService() as any);
        copyToClipboardMock.mockReset();
        readClipboardTextMock.mockReset();
        readClipboardTextMock.mockResolvedValue('');
        mockService.chat.mockImplementation(async function* () {
            yield { content: 'Hello' };
            yield { content: ' World' };
        });
        plugin = new AICoderPlugin(renderSpy);
    });

    afterEach(async () => {
        await fs.remove(logPath);
        for (const filePath of createdSessionFiles) {
            await fs.remove(filePath);
        }
    });

    const aicoderConfig = buildConfig() as any;

    it('works', () => {
        expect(plugin.id).toBe('aicoder');
    });

    it('renders the configured model in the header before any keypress', () => {
        const configuredPlugin = new AICoderPlugin(renderSpy, aicoderConfig);

        expect(configuredPlugin.renderLines(80)[0]).toContain('Provider: Ollama {yellow-fg}[+]{/yellow-fg}');
        expect(configuredPlugin.renderLines(80)[0]).toContain('Model: qwen3.5:9b {yellow-fg}[+]{/yellow-fg}');
    });

    it('lists supported builtin, prompt template, and skill slash commands', () => {
        const tempDir = path.join(process.cwd(), 'temp');
        const configuredPlugin = new AICoderPlugin(
            renderSpy,
            aicoderConfig,
            [{
                name: 'review',
                description: 'Review code changes',
                filePath: path.join(tempDir, 'review.md'),
                baseDir: tempDir,
                disableModelInvocation: false,
                sourceInfo: createSyntheticSourceInfo(path.join(tempDir, 'review.md'), { source: 'test', baseDir: tempDir }),
            }],
            [{
                name: 'plan',
                description: 'Plan the next change',
                content: 'Plan the task',
                filePath: path.join(tempDir, 'plan.md'),
                sourceInfo: createSyntheticSourceInfo(path.join(tempDir, 'plan.md'), { source: 'test', baseDir: tempDir }),
            }],
        );

        (configuredPlugin as any).draft = '/';
        const commandNames = (configuredPlugin as any).getAvailableSlashCommands().map((command: { name: string }) => command.name);

        expect(commandNames).toContain('session');
        expect(commandNames).toContain('export');
        expect(commandNames).toContain('hotkeys');
        expect(commandNames).toContain('scoped-models');
        expect(commandNames).toContain('login');
        expect(commandNames).toContain('reload');
        expect(commandNames).toContain('plan');
        expect(commandNames).toContain('skill:review');
    });

    it('manages draft and navigation', async () => {
        await plugin.handleKey('a', { name: '' }, {} as any);
        await plugin.handleKey('b', { name: '' }, {} as any);
        expect((plugin as any).draft).toBe('ab');

        await plugin.handleKey('', { name: 'backspace' }, {} as any);
        expect((plugin as any).draft).toBe('a');
    });

    it('allows typing multiple chars after sendMessage (hidden-typing regression)', async () => {
        // Simulate a full conversation: type, send, type again
        await plugin.handleKey('', { name: '' }, aicoderConfig);
        (plugin as any).draft = 'first message';
        await plugin.sendMessage();
        await new Promise(resolve => setImmediate(resolve));

        // After send: draft is '', cursorRow = -1 (sticky bottom)
        expect((plugin as any).draft).toBe('');

        // Simulate typing three characters with realistic key shape (full property set)
        await plugin.handleKey('h', { name: 'h', full: 'h', sequence: 'h' }, aicoderConfig);
        expect((plugin as any).draft).toBe('h');

        await plugin.handleKey('i', { name: 'i', full: 'i', sequence: 'i' }, aicoderConfig);
        expect((plugin as any).draft).toBe('hi');

        await plugin.handleKey('!', { name: '!', full: '!', sequence: '!' }, aicoderConfig);
        expect((plugin as any).draft).toBe('hi!');

        // Rendered Prompt box should show the draft
        const lines = plugin.renderLines(80, 20);
        expect(lines.some((line: string) => line.includes('hi!'))).toBe(true);
    });

    it('allows uppercase prompt input without triggering clipboard shortcuts', async () => {
        await plugin.handleKey('C', { name: 'c', full: 'C', sequence: 'C', ctrl: false, meta: false, shift: true }, aicoderConfig);
        await plugin.handleKey('M', { name: 'm', full: 'M', sequence: 'M', ctrl: false, meta: false, shift: true }, aicoderConfig);

        expect((plugin as any).draft).toBe('CM');
        expect(copyToClipboardMock).not.toHaveBeenCalled();
    });


    it('handles Esc to clear draft', async () => {
        (plugin as any).draft = 'some text';
        await plugin.handleKey('', { name: 'escape' }, {} as any);
        expect((plugin as any).draft).toBe('');
    });

    it('sends messages and handles streaming response', async () => {
        (plugin as any).draft = 'test message';
        await plugin.sendMessage();

        expect((plugin as any).messages.length).toBe(2);
        expect((plugin as any).messages[1].content).toBe('Hello World');
        expect((plugin as any).draft).toBe('');
        expect(getHistorySnapshot().items[0]).toEqual({ request: 'test message', response: 'Hello World' });
    });

    it('clears the prompt box immediately when Enter queues a prompt', async () => {
        await plugin.handleKey('', { name: '' }, aicoderConfig);
        (plugin as any).draft = 'queued from keyboard';
        (plugin as any).nav.resetCursor('queued from keyboard'.length);

        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, aicoderConfig);

        expect((plugin as any).draft).toBe('');
        expect((plugin as any).nav.getCursorCol()).toBe(0);
        expect((plugin as any).messages[0]).toMatchObject({ role: 'user', content: 'queued from keyboard' });
    });

    it('stores Ollama metadata and toggles it inline under the response', async () => {
        await plugin.handleKey('', { name: '' }, aicoderConfig);

        mockService.chat.mockImplementation(async function* () {
            yield { content: 'Hello World' };
            yield {
                metadata: {
                    model: 'qwen3.5:9b',
                    prompt_eval_count: 18,
                    eval_count: 42,
                    total_duration: 125_000_000,
                    done: true,
                },
            };
        });

        (plugin as any).draft = 'show metadata';
        await plugin.sendMessage();

        expect((plugin as any).messages[1]).toMatchObject({
            content: 'Hello World',
            metadata: {
                model: 'qwen3.5:9b',
                prompt_eval_count: 18,
                eval_count: 42,
                total_duration: 125_000_000,
                done: true,
            },
        });

        const collapsedLines = plugin.renderLines(80);
        expect(collapsedLines[0]).toContain('Provider: Ollama {yellow-fg}[+]{/yellow-fg}');
        expect(collapsedLines[0]).toContain('Model: qwen3.5:9b {yellow-fg}[+]{/yellow-fg}');
        const metadataRow = collapsedLines.findIndex((line: string) => line.includes('Metadata:'));
        expect(metadataRow).toBeGreaterThan(-1);

        (plugin as any).nav.resetCursor(0, metadataRow);
        await plugin.handleKey('', { name: 'space', sequence: ' ' }, aicoderConfig);

        const expandedLines = plugin.renderLines(80);
        expect(expandedLines.some((line: string) => line.includes('Metadata: {yellow-fg}[-]{/yellow-fg}'))).toBe(true);
        expect(expandedLines.some((line: string) => line.includes('View: {yellow-fg}Parsed{/yellow-fg}'))).toBe(true);
        expect(expandedLines.some((line: string) => line.includes('prompt tokens'))).toBe(true);
        expect(expandedLines.some((line: string) => line.includes('response tokens'))).toBe(true);
        expect(expandedLines.some((line: string) => line.includes('125.00 ms'))).toBe(true);

        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, aicoderConfig);
        expect(plugin.renderLines(80).some((line: string) => line.includes('prompt tokens'))).toBe(false);
    });

    it('switches metadata between parsed and raw on the separate view row', async () => {
        await plugin.handleKey('', { name: '' }, aicoderConfig);
        (plugin as any).messages = [{
            role: 'assistant',
            content: 'Final answer',
            metadata: {
                model: 'qwen3.5:9b',
                eval_count: 42,
                done: true,
            },
            metadataOpen: true,
        }];

        const metadataViewRow = plugin.renderLines(80).findIndex((line: string) => line.includes('View: {yellow-fg}Parsed{/yellow-fg}'));
        expect(metadataViewRow).toBeGreaterThan(-1);

        (plugin as any).nav.resetCursor(0, metadataViewRow);
        await plugin.handleKey('', { name: 'left', sequence: '\u001b[D' }, aicoderConfig);

        const rawLines = plugin.renderLines(80);
        expect(rawLines.some((line: string) => line.includes('View: {yellow-fg}Raw{/yellow-fg}'))).toBe(true);
        expect(rawLines.some((line: string) => line.includes('"model": "qwen3.5:9b"'))).toBe(true);

        await plugin.handleKey('', { name: 'right', sequence: '\u001b[C' }, aicoderConfig);

        const parsedLines = plugin.renderLines(80);
        expect(parsedLines.some((line: string) => line.includes('View: {yellow-fg}Parsed{/yellow-fg}'))).toBe(true);
        expect(parsedLines.some((line: string) => line.includes('response tokens'))).toBe(true);
    });

    it('reveals metadata content immediately after expanding it in a short viewport', async () => {
        await plugin.handleKey('', { name: '' }, aicoderConfig);
        (plugin as any).messages = [{
            role: 'assistant',
            content: 'line one line two line three line four',
            metadata: {
                model: 'qwen3.5:9b',
                prompt_eval_count: 18,
                eval_count: 42,
                total_duration: 125_000_000,
                done: true,
            },
            metadataOpen: false,
        }];

        const collapsedLines = plugin.renderLines(50, 9);
        const metadataRow = collapsedLines.findIndex((line: string) => line.includes('Metadata:'));

        expect(metadataRow).toBeGreaterThan(-1);

        (plugin as any).nav.resetCursor(0, metadataRow);
        await plugin.handleKey('', { name: 'space', sequence: ' ' }, aicoderConfig);

        const expandedLines = plugin.renderLines(50, 9);
        expect(expandedLines.some((line: string) => line.includes('View: {yellow-fg}Parsed{/yellow-fg}'))).toBe(true);
        expect(expandedLines.some((line: string) => line.includes('field'))).toBe(true);
    });

    it('shows request-sent progress until the first response chunk arrives', async () => {
        let releaseStream: (() => void) | null = null;
        mockService.chat.mockImplementation(async function* () {
            await new Promise<void>(resolve => {
                releaseStream = resolve;
            });
            yield { content: 'Final answer' };
        });

        await plugin.handleKey('', { name: '' }, aicoderConfig);
        (plugin as any).draft = 'Wait for it';

        const pendingRequest = plugin.sendMessage();
        await new Promise(resolve => setImmediate(resolve));

        expect(plugin.renderLines(80).some((line: string) => line.includes('Request sent to Ollama'))).toBe(true);

        expect(releaseStream).not.toBeNull();
        releaseStream!();
        await pendingRequest;

        expect(plugin.renderLines(80).some((line: string) => line.includes('Request sent to Ollama'))).toBe(false);
        expect(plugin.renderLines(80).some((line: string) => line.includes('Final answer'))).toBe(true);
    });

    it('keeps past transcript rows visible while a streamed response continues after scrolling up', async () => {
        let releaseStream: (() => void) | null = null;
        mockService.chat.mockImplementation(async function* () {
            yield { content: 'Latest' };
            await new Promise<void>(resolve => {
                releaseStream = resolve;
            });
            yield { content: ' update' };
        });

        await plugin.handleKey('', { name: '' }, aicoderConfig);
        (plugin as any).messages = Array.from({ length: 8 }, (_value, index) => ({
            role: 'assistant',
            content: `history ${index}`,
        }));
        (plugin as any).draft = 'scroll test';

        const pendingRequest = plugin.sendMessage();
        await new Promise(resolve => setImmediate(resolve));

        plugin.renderLines(50, 9);
        for (let index = 0; index < 20; index += 1) {
            await plugin.handleKey('', { name: 'up', sequence: '\u001b[A' }, aicoderConfig);
        }

        expect(plugin.renderLines(50, 9).some((line: string) => line.includes('history 0'))).toBe(true);

        expect(releaseStream).not.toBeNull();
        releaseStream!();
        await pendingRequest;

        expect(plugin.renderLines(50, 9).some((line: string) => line.includes('history 0'))).toBe(true);
    });

    it('writes readable request and attachment logs', async () => {
        plugin.restoreState('/home/aman/Desktop/VIMAI', {});
        plugin.onOpenFilesChanged?.(['/tmp/example.ts']);
        await plugin.handleKey('@', { name: '@', full: '@', sequence: '@', ctrl: false, meta: false, shift: false }, buildConfig() as any);

        (plugin as any).draft = 'Explain the change';
        await plugin.sendMessage();

        const content = await fs.readFile(logPath, 'utf-8');
        expect(content).toContain('attached /tmp/example.ts');
        expect(content).toContain('sent prompt with 1 attachments using qwen3.5:9b (thinking on): Explain the change');
        expect(content).toContain('assistant> Hello');
        expect(content).toContain('assistant>  World');
        expect(content).toContain('received response from');
    });

    it('persists and restores state correctly', () => {
        const state = {
            draft: 'saved',
            messages: [{ role: 'user', content: 'hi' }],
            attachments: [{ path: 'f.ts', type: 'file' }],
            promptQueue: [{ id: '1', content: 'queued next', attachments: [] }],
        };
        plugin.restoreState('/cwd', state);
        expect((plugin as any).cwd).toBe('/cwd');
        expect((plugin as any).draft).toBe('saved');
        expect((plugin as any).promptQueue).toHaveLength(1);

        const persisted = plugin.persistState();
        expect(persisted.draft).toBe('saved');
        expect(persisted.promptQueue).toEqual([{ id: '1', content: 'queued next', attachments: [] }]);
    });

    it('handles streaming errors gracefully', async () => {
        mockService.chat.mockImplementation(async function* () {
            throw new Error('Explosion');
        });
        (plugin as any).draft = 'test';
        await plugin.sendMessage();
        expect((plugin as any).messages[1].content).toContain('Error: Error: Explosion');
    });

    it('copies the last assistant response through /copy', async () => {
        (plugin as any).messages = [{ id: 'assistant-1', parentId: null, role: 'assistant', content: 'copy me' }];
        (plugin as any).messageTree = { 'assistant-1': (plugin as any).messages[0] };
        (plugin as any).draft = '/copy';

        await plugin.sendMessage();

        expect(copyToClipboardMock).toHaveBeenCalledWith('copy me');
        expect((plugin as any).messages.at(-1).content).toContain('Copied the last assistant response');
    });

    it('stores and reports session metadata through /name and /session', async () => {
        (plugin as any).draft = '/name Release Alpha';
        await plugin.sendMessage();

        expect(getRuntime().sessionManager.getSessionName()).toBe('Release Alpha');

        (plugin as any).draft = '/session';
        await plugin.sendMessage();

        expect((plugin as any).messages.at(-1).content).toContain('Name: Release Alpha');
    });

    it('scopes and resets model visibility through /scoped-models', async () => {
        (plugin as any).availableModels = ['qwen3.5:9b', 'deepseek-r1', 'llama3.2'];
        (plugin as any).selectedModelIdx = 0;

        (plugin as any).draft = '/scoped-models deepseek-r1 llama3.2';
        await plugin.sendMessage();

        expect((plugin as any).availableModels).toEqual(['deepseek-r1', 'llama3.2']);
        expect((plugin as any).messages.at(-1).content).toContain('Scoped models updated');

        const refreshSpy = vi.spyOn(plugin as any, 'refreshAvailableModels').mockResolvedValue(undefined);
        (plugin as any).draft = '/scoped-models reset';
        await plugin.sendMessage();

        expect(refreshSpy).toHaveBeenCalledTimes(1);
        expect((plugin as any).messages.at(-1).content).toContain('Model scope reset');
        refreshSpy.mockRestore();
    });

    it('reloads runtime resources through /reload', async () => {
        const runtime = getRuntime();
        const refreshSpy = vi.spyOn(plugin as any, 'refreshAvailableModels').mockResolvedValue(undefined);
        const setResourcesSpy = vi.spyOn(runtime, 'setResources');

        (plugin as any).draft = '/reload';
        await plugin.sendMessage();

        expect(refreshSpy).toHaveBeenCalledTimes(1);
        expect(setResourcesSpy).toHaveBeenCalled();
        expect((plugin as any).messages.at(-1).content).toContain('Reloaded models, skills, and prompt templates.');
        setResourcesSpy.mockRestore();
        refreshSpy.mockRestore();
    });

    it('summarizes unreleased changelog entries through /changelog', async () => {
        const changelogRoot = path.join(process.cwd(), 'temp', `aicoder-changelog-${Date.now()}`);
        const changelogPath = path.join(changelogRoot, 'CHANGELOG.md');
        createdSessionFiles.push(changelogRoot);

        await fs.outputFile(changelogPath, [
            '## [Unreleased]',
            '### Added',
            '- Added /reload command',
            '## [0.0.1]',
            '- Initial release',
        ].join('\n'));

        plugin.restoreState(changelogRoot, {});
        (plugin as any).draft = '/changelog';
        await plugin.sendMessage();

        const latestMessage = (plugin as any).messages.at(-1).content;
        expect(latestMessage).toContain('Changelog (Unreleased)');
        expect(latestMessage).toContain('Added /reload command');
    });

    it('manages provider auth through /login and /logout', async () => {
        const refreshSpy = vi.spyOn(plugin as any, 'refreshAvailableModels').mockResolvedValue(undefined);

        (plugin as any).draft = '/login openai test-key';
        await plugin.sendMessage();
        expect((plugin as any).messages.at(-1).content).toContain('Configured runtime auth for provider "openai".');

        (plugin as any).draft = '/logout openai';
        await plugin.sendMessage();
        expect((plugin as any).messages.at(-1).content).toContain('Removed auth for provider "openai".');

        expect(refreshSpy).toHaveBeenCalledTimes(2);
        refreshSpy.mockRestore();
    });

    it('shows a terminal hint through /quit', async () => {
        (plugin as any).draft = '/quit';
        await plugin.sendMessage();

        expect((plugin as any).messages.at(-1).content).toContain('Use Ctrl+C in the terminal to quit VIMAI.');
    });

    it('imports a saved session file into the TUI transcript', async () => {
        const sessionFile = await createSessionFile('imported request', 'imported response', 'Imported Session');

        plugin.restoreState(process.cwd(), {});
        (plugin as any).draft = `/import ${sessionFile}`;

        await plugin.sendMessage();

        expect((plugin as any).messages.map((message: { content: string }) => message.content)).toContain('imported request');
        expect((plugin as any).messages.map((message: { content: string }) => message.content)).toContain('imported response');
        expect((plugin as any).messages.at(-1).content).toContain(`Imported session from ${sessionFile}`);
    });

    it('resumes a saved session and exports it to HTML', async () => {
        const sessionFile = await createSessionFile('saved request', 'saved response', 'Saved Session');
        const exportPath = path.join(process.cwd(), 'temp', `aicoder-export-${Date.now()}.html`);
        createdSessionFiles.push(exportPath);

        plugin.restoreState(process.cwd(), {});
        (plugin as any).draft = `/resume ${sessionFile}`;
        await plugin.sendMessage();

        expect((plugin as any).messages.map((message: { content: string }) => message.content)).toContain('saved request');
        expect((plugin as any).messages.map((message: { content: string }) => message.content)).toContain('saved response');

        (plugin as any).draft = `/export ${exportPath}`;
        await plugin.sendMessage();

        expect(await fs.pathExists(exportPath)).toBe(true);
        const html = await fs.readFile(exportPath, 'utf-8');
        const sessionDataMatch = html.match(/<script id="session-data" type="application\/json">([^<]+)<\/script>/);

        expect(sessionDataMatch?.[1]).toBeTruthy();

        const exportedSession = JSON.parse(Buffer.from(sessionDataMatch![1], 'base64').toString('utf-8')) as {
            entries: Array<{ type: string; message?: { request?: string; response?: string } }>;
        };

        expect(exportedSession.entries.some((entry) => entry.type === 'message' && entry.message?.request === 'saved request')).toBe(true);
        expect(exportedSession.entries.some((entry) => entry.type === 'message' && entry.message?.response === 'saved response')).toBe(true);
    });

    it('simulates tool call and loop-back', async () => {
        mockService.chat.mockImplementation(async function* () {
            yield { content: 'TOOL_CALL: run_command({"command": "ls"})' };
            yield { content: ' - Done' };
        });

        (plugin as any).draft = 'run something';
        await plugin.sendMessage();

        // Final message should contain everything yielded
        expect((plugin as any).messages.length).toBe(2);
        expect((plugin as any).messages[1].content).toContain('Done');
    });

    it('handles vertical navigation correctly', () => {
        (plugin as any).messages = [{ role: 'user', content: 'test' }];
        (plugin as any).nav.resetCursor(0, 0);
        plugin.handleKey('', { name: 'down', sequence: '\u001b[B' }, buildConfig() as any);
        const afterDown = (plugin as any).nav.getCursorRow();
        expect(afterDown).toBeGreaterThan(0);
        plugin.handleKey('', { name: 'up', sequence: '\u001b[A' }, buildConfig() as any);
        expect((plugin as any).nav.getCursorRow()).toBe(afterDown - 1);
    });

    it('adds a real workspace attachment instead of a mock path', async () => {
        plugin.restoreState(process.cwd(), {});
        await plugin.handleKey('@', { name: '@', full: '@', sequence: '@', ctrl: false, meta: false, shift: false }, buildConfig({ default_show_mode: 'raw' }) as any);

        expect((plugin as any).attachments).toHaveLength(1);
        expect((plugin as any).attachments[0].path).toContain('vimai.toml');
        expect((plugin as any).attachments[0].type).toBe('context');
        expect((plugin as any).metadataParsed).toBe(false);
        expect((plugin as any).options.num_ctx).toBe(32768);
    });

    it('prefers the most recent open file as an attachment', async () => {
        plugin.restoreState('/home/aman/Desktop/VIMAI', {});
        plugin.onOpenFilesChanged?.(['/tmp/a.ts', '/tmp/b.ts']);
        await plugin.handleKey('@', { name: '@', full: '@', sequence: '@', ctrl: false, meta: false, shift: false }, buildConfig() as any);

        expect((plugin as any).attachments[0]).toEqual({ path: '/tmp/b.ts', type: 'file' });
    });

    it('refreshes models from the configured endpoint when the refresh shortcut is used', async () => {
        (plugin as any).modelOpen = true;

        const commands = await plugin.handleKey('', { name: 'r', full: 'C-r', sequence: '\u0012', ctrl: true, meta: false, shift: false }, buildConfig() as any);

        expect(mockService.listModels).toHaveBeenCalledWith('http://127.0.0.1:11434/api/generate');
        expect(commands).toEqual([{ type: 'SetStatus', payload: 'Refreshed available models' }]);
    });

    it('opens the model menu with installed Ollama models only', async () => {
        (plugin as any).nav.resetCursor(0, 0);

        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, buildConfig() as any);

        expect(mockService.listModels).toHaveBeenCalledWith('http://127.0.0.1:11434/api/generate');
        expect((plugin as any).modelOpen).toBe(true);
        expect((plugin as any).availableModels).toEqual(['qwen3.5:9b', 'deepseek-r1']);
        expect(plugin.renderLines(80).some((line: string) => line.includes('deepseek-r1'))).toBe(true);
        expect(plugin.renderLines(80).some((line: string) => line.includes('llama3'))).toBe(false);
    });

    it('streams thinking output immediately and forwards the thinking-mode config', async () => {
        let releaseStream: (() => void) | null = null;
        mockService.chat.mockImplementation(async function* (_cwd: string, _messages: unknown[], _attachments: unknown[], runtimeConfig: any) {
            expect(runtimeConfig).toMatchObject({
                endpoint: 'http://127.0.0.1:11434/api/generate',
                model: 'qwen3.5:9b',
                useThinkingModel: false,
            });

            yield { thinking: 'Reasoning in public' };
            await new Promise<void>(resolve => {
                releaseStream = resolve;
            });
            yield { content: 'Final answer' };
        });

        await plugin.handleKey('', { name: '' }, buildConfig({ use_thinking_model: false }) as any);

        (plugin as any).draft = 'Explain this';
        const pending = plugin.sendMessage();
        await new Promise(resolve => setImmediate(resolve));

        expect(renderSpy).toHaveBeenCalled();
        expect(plugin.renderLines(80).some((line: string) => line.includes('THINKING:'))).toBe(true);
        expect(plugin.renderLines(80).some((line: string) => line.includes('Reasoning in public'))).toBe(true);
        expect(plugin.renderLines(80).some((line: string) => line.includes('ASSISTANT:'))).toBe(false);

        await (plugin as any).flushPendingLogWrites();
        const streamingLogContent = await fs.readFile(logPath, 'utf-8');
        expect(streamingLogContent).toContain('thinking> Reasoning in public');

        expect(releaseStream).not.toBeNull();
        releaseStream!();
        await pending;

        const finalLogContent = await fs.readFile(logPath, 'utf-8');
        expect(finalLogContent).toContain('assistant> Final answer');
        expect((plugin as any).messages.at(-1)).toMatchObject({
            content: 'Final answer',
            thinking: 'Reasoning in public',
        });
        expect(plugin.renderLines(80).some((line: string) => line.includes('Reasoning in public'))).toBe(true);
    });

    it('opens and navigates options with keyboard controls', async () => {
        (plugin as any).nav.resetCursor(0, 1);
        await plugin.handleKey('', { name: 'space', sequence: ' ' }, aicoderConfig);
        expect((plugin as any).optionsOpen).toBe(true);
        expect((plugin as any).selectedOptionIdx).toBe(0);
        expect((plugin as any).selectedIndex()).toBe(1);

        await plugin.handleKey('', { name: 'down', sequence: '\u001b[B' }, aicoderConfig);
        expect((plugin as any).selectedOptionIdx).toBe(0);

        await plugin.handleKey('', { name: 'down', sequence: '\u001b[B' }, aicoderConfig);
        expect((plugin as any).selectedOptionIdx).toBe(1);

        const previousTopP = (plugin as any).options.top_p;
        await plugin.handleKey('', { name: 'right', sequence: '\u001b[C' }, aicoderConfig);
        expect((plugin as any).options.top_p).not.toBe(previousTopP);

        await plugin.handleKey('', { name: 'up', sequence: '\u001b[A' }, aicoderConfig);
        await plugin.handleKey('', { name: 'up', sequence: '\u001b[A' }, aicoderConfig);
        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, aicoderConfig);
        expect((plugin as any).optionsOpen).toBe(false);
    });

    it('collapses options with space from an option row', async () => {
        (plugin as any).nav.resetCursor(0, 1);
        await plugin.handleKey('', { name: 'space', sequence: ' ' }, aicoderConfig);
        await plugin.handleKey('', { name: 'down', sequence: '\u001b[B' }, aicoderConfig);

        expect((plugin as any).optionsOpen).toBe(true);
        expect((plugin as any).selectedIndex()).toBe(2);

        await plugin.handleKey('', { name: 'space', sequence: ' ' }, aicoderConfig);

        expect((plugin as any).optionsOpen).toBe(false);
        expect((plugin as any).selectedIndex()).toBe(1);
    });

    it('only toggles options when the options row is selected', async () => {
        (plugin as any).nav.resetCursor(0, 0);
        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, aicoderConfig);
        expect((plugin as any).optionsOpen).toBe(false);
        expect((plugin as any).modelOpen).toBe(true);

        await plugin.handleKey('', { name: 'left', sequence: '\u001b[D' }, aicoderConfig);
        await plugin.handleKey('', { name: 'left', sequence: '\u001b[D' }, aicoderConfig);
        await plugin.handleKey('', { name: 'space', sequence: ' ' }, aicoderConfig);
        expect((plugin as any).providerOpen).toBe(true);

        await plugin.handleKey('', { name: 'left', sequence: '\u001b[D' }, aicoderConfig);
        (plugin as any).nav.resetCursor(0, 1);
        await plugin.handleKey('', { name: 'space', sequence: ' ' }, aicoderConfig);
        expect((plugin as any).optionsOpen).toBe(true);
    });

    it('does not treat j and k as AICoder navigation anymore', async () => {
        (plugin as any).nav.resetCursor(0, 1);
        await plugin.handleKey('', { name: 'space', sequence: ' ' }, aicoderConfig);
        expect((plugin as any).selectedOptionIdx).toBe(0);

        await plugin.handleKey('j', { name: 'j', sequence: 'j' }, aicoderConfig);
        expect((plugin as any).selectedOptionIdx).toBe(0);
        expect((plugin as any).draft).toBe('');
    });

    it('supports selecting, copying, cutting, and pasting in the prompt with system shortcuts', async () => {
        (plugin as any).draft = 'hello world';
        (plugin as any).nav.resetCursor('hello world'.length);

        await plugin.handleKey('', { name: 'a', full: 'C-a', sequence: '\u0001', ctrl: true, meta: false, shift: false }, aicoderConfig);
        expect((plugin as any).promptSelectionAnchorCol).toBe(0);
        expect((plugin as any).nav.getCursorCol()).toBe(11);

        await plugin.handleKey('', { name: 'c', full: 'C-S-c', sequence: 'C', ctrl: true, meta: false, shift: true }, aicoderConfig);
        expect(copyToClipboardMock).toHaveBeenCalledWith('hello world');

        copyToClipboardMock.mockClear();
        await plugin.handleKey('', { name: 'x', full: 'C-x', sequence: '\u0018', ctrl: true, meta: false, shift: false }, aicoderConfig);
        expect(copyToClipboardMock).toHaveBeenCalledWith('hello world');
        expect((plugin as any).draft).toBe('');

        readClipboardTextMock.mockResolvedValue('pasted text');
        await plugin.handleKey('', { name: 'v', full: 'C-v', sequence: '\u0016', ctrl: true, meta: false, shift: false }, aicoderConfig);
        expect((plugin as any).draft).toBe('pasted text');
        expect((plugin as any).nav.getCursorCol()).toBe('pasted text'.length);
    });

    it('supports mouse prompt selection and logs selection copy and paste activity', async () => {
        (plugin as any).draft = 'alpha beta gamma';
        const lines = plugin.renderLines(80, 8);
        const promptRow = lines.findIndex((line: string) => line.includes('alpha beta gamma'));

        expect(promptRow).toBeGreaterThan(-1);

        plugin.handleMouseDown?.({} as any, AICODER_ROW_MARKER_WIDTH + 2 + 6, promptRow);
        plugin.handleMouseDrag?.({} as any, AICODER_ROW_MARKER_WIDTH + 2 + 10, promptRow);
        plugin.handleMouseUp?.({} as any, AICODER_ROW_MARKER_WIDTH + 2 + 10, promptRow);

        expect((plugin as any).selectedPromptText()).toBe('beta');

        await plugin.handleKey('', { name: 'c', full: 'C-S-c', sequence: 'C', ctrl: true, meta: false, shift: true }, aicoderConfig);
        expect(copyToClipboardMock).toHaveBeenLastCalledWith('beta');

        readClipboardTextMock.mockResolvedValue(' delta');
        (plugin as any).clearPromptSelection();
        (plugin as any).nav.resetCursor((plugin as any).draft.length);
        await plugin.handleKey('', { name: 'v', full: 'C-v', sequence: '\u0016', ctrl: true, meta: false, shift: false }, aicoderConfig);

        expect((plugin as any).draft).toBe('alpha beta gamma delta');

        const content = await fs.readFile(logPath, 'utf-8');
        expect(content).toContain('prompt selected');
        expect(content).toContain('"beta"');
        expect(content).toContain('prompt copied');
        expect(content).toContain('prompt pasted');
        expect(content).toContain('" delta"');
    });

    it('supports transcript drag selection and copying with logs', async () => {
        (plugin as any).messages = [
            { role: 'assistant', content: 'alpha response' },
            { role: 'user', content: 'beta request' },
        ];

        const lines = plugin.renderLines(80, 10);
        const firstTranscriptRow = lines.findIndex((line: string) => line.includes('alpha response'));
        const secondTranscriptRow = lines.findIndex((line: string) => line.includes('beta request'));

        expect(firstTranscriptRow).toBeGreaterThan(-1);
        expect(secondTranscriptRow).toBeGreaterThan(firstTranscriptRow);

        plugin.handleMouseDown?.({} as any, 0, firstTranscriptRow);
        plugin.handleMouseDrag?.({} as any, 0, secondTranscriptRow);
        plugin.handleMouseUp?.({} as any, 0, secondTranscriptRow);

        await plugin.handleKey('', { name: 'c', full: 'C-S-c', sequence: 'C', ctrl: true, meta: false, shift: true }, aicoderConfig);

        expect(copyToClipboardMock).toHaveBeenLastCalledWith('ASSISTANT: alpha response\nUSER: beta request');

        const content = await fs.readFile(logPath, 'utf-8');
        expect(content).toContain('transcript selected');
        expect(content).toContain('ASSISTANT: alpha response\\nUSER: beta request');
        expect(content).toContain('transcript copied');
    });

    it('resets options from the menu without losing the configured defaults', async () => {
        await plugin.handleKey('', { name: '' }, aicoderConfig);

        (plugin as any).options.temperature = 1.3;
        (plugin as any).options.top_k = 90;
        (plugin as any).options.num_ctx = 4096;
        (plugin as any).optionsOpen = true;
        (plugin as any).nav.resetCursor(0, 2 + AICODER_OPTION_DEFINITIONS.length - 1);

        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, aicoderConfig);

        expect((plugin as any).options).toMatchObject({
            temperature: 0.7,
            top_k: 40,
            num_ctx: 32768,
        });
    });

    it('keeps concurrent requests isolated when parallel requests are enabled', async () => {
        let releaseFirst: (() => void) | null = null;
        let releaseSecond: (() => void) | null = null;
        mockService.chat.mockImplementation(async function* (_cwd: string, messages: Array<{ role: string; content: string }>) {
            const prompt = messages.at(-1)?.content;
            if (prompt === 'first') {
                yield { content: 'Alpha' };
                await new Promise<void>(resolve => {
                    releaseFirst = resolve;
                });
                yield { content: ' done' };
                return;
            }

            yield { content: 'Beta' };
            await new Promise<void>(resolve => {
                releaseSecond = resolve;
            });
            yield { content: ' done' };
        });

        await plugin.handleKey('', { name: '' }, buildConfig({ no_of_parallel_requests: 2 }) as any);

        (plugin as any).draft = 'first';
        const firstRequest = plugin.sendMessage();
        await new Promise(resolve => setImmediate(resolve));

        (plugin as any).draft = 'second';
        const secondRequest = plugin.sendMessage();
        await new Promise(resolve => setImmediate(resolve));

        expect((plugin as any).messages.filter((message: any) => message.pending)).toHaveLength(2);
        expect(plugin.renderLines(80).some((line: string) => line.includes('Alpha'))).toBe(true);
        expect(plugin.renderLines(80).some((line: string) => line.includes('Beta'))).toBe(true);

        expect(releaseSecond).not.toBeNull();
        releaseSecond!();
        await secondRequest;
        expect(releaseFirst).not.toBeNull();
        releaseFirst!();
        await firstRequest;

        expect((plugin as any).messages.filter((message: any) => message.role === 'assistant').map((message: any) => message.content)).toEqual(['Alpha done', 'Beta done']);
    });

    it('queues prompts in separate boxes and starts the next one after the current response completes', async () => {
        let releaseFirst: (() => void) | null = null;
        const secondStarted = vi.fn();

        mockService.chat.mockImplementation(async function* (_cwd: string, messages: Array<{ role: string; content: string }>) {
            const prompt = messages.at(-1)?.content;
            if (prompt === 'first') {
                yield { content: 'Alpha' };
                await new Promise<void>(resolve => {
                    releaseFirst = resolve;
                });
                yield { content: ' done' };
                return;
            }

            secondStarted();
            yield { content: 'Beta done' };
        });

        await plugin.handleKey('', { name: '' }, aicoderConfig);

        (plugin as any).draft = 'first';
        const firstRequest = plugin.sendMessage();
        await new Promise(resolve => setImmediate(resolve));

        (plugin as any).draft = 'second';
        const secondRequest = plugin.sendMessage();
        await new Promise(resolve => setImmediate(resolve));

        expect(secondStarted).not.toHaveBeenCalled();
        expect((plugin as any).promptQueue).toHaveLength(1);
        expect((plugin as any).activePromptDisplays).toHaveLength(1);
        expect(plugin.renderLines(80, 12).some((line: string) => line.includes('Sent 1'))).toBe(true);
        expect(plugin.renderLines(80, 12).some((line: string) => line.includes('first'))).toBe(true);
        expect(plugin.renderLines(80, 12).some((line: string) => line.includes('Queued 1'))).toBe(true);
        expect(plugin.renderLines(80, 12).some((line: string) => line.includes('second'))).toBe(true);

        expect(releaseFirst).not.toBeNull();
        releaseFirst!();
        await firstRequest;
        await secondRequest;

        expect(secondStarted).toHaveBeenCalledTimes(1);
        expect((plugin as any).promptQueue).toHaveLength(0);
        expect((plugin as any).activePromptDisplays).toHaveLength(0);
        expect((plugin as any).messages.filter((message: any) => message.role === 'assistant').map((message: any) => message.content)).toEqual(['Alpha done', 'Beta done']);
    });

    it('keeps the sent prompt visible in its own box while the response is still streaming', async () => {
        let releaseStream: (() => void) | null = null;
        mockService.chat.mockImplementation(async function* () {
            yield { thinking: 'Working' };
            await new Promise<void>(resolve => {
                releaseStream = resolve;
            });
            yield { content: 'Done' };
        });

        await plugin.handleKey('', { name: '' }, aicoderConfig);
        (plugin as any).draft = 'visible request';

        const pendingRequest = plugin.sendMessage();
        await new Promise(resolve => setImmediate(resolve));

        const pendingLines = plugin.renderLines(80, 12);
        expect(pendingLines.some((line: string) => line.includes('Sent 1'))).toBe(true);
        expect(pendingLines.some((line: string) => line.includes('visible request'))).toBe(true);

        expect(releaseStream).not.toBeNull();
        releaseStream!();
        await pendingRequest;

        expect(plugin.renderLines(80, 12).some((line: string) => line.includes('Sent 1'))).toBe(false);
    });

    it('toggles menus via handleClick', () => {
        const visibleHeader = plugin.renderLines(80)[0].replace(/\{[^}]+\}/g, '');
        const modelCol = visibleHeader.indexOf('Model:') + 1;
        const providerCol = visibleHeader.indexOf('Provider:') + 1;

        plugin.handleClick({} as any, modelCol, 0);
        expect((plugin as any).modelOpen).toBe(true);
        expect((plugin as any).providerOpen).toBe(false);

        plugin.handleClick({} as any, providerCol, 0);
        expect((plugin as any).providerOpen).toBe(true);
        expect((plugin as any).modelOpen).toBe(false);
    });

    it('adjusts parameters via handleClick in Options menu', () => {
        (plugin as any).optionsOpen = true;
        const initialTemp = (plugin as any).options.temperature;

        // Mock click on temperature line (row 2 if modelOpen is false)
        plugin.handleClick({} as any, 5, 2);
        expect((plugin as any).options.temperature).toBeCloseTo(initialTemp + 0.1);
    });

    it('switches models via handleClick in Model menu', () => {
        (plugin as any).availableModels = ['qwen3.5:9b', 'deepseek-r1'];
        (plugin as any).modelOpen = true;
        // Mock click on second model (row 3)
        plugin.handleClick({} as any, 5, 3);
        expect((plugin as any).selectedModelIdx).toBe(1);
        expect((plugin as any).modelOpen).toBe(false);
    });
});
