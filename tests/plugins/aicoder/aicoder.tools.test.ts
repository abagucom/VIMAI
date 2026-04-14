import { beforeEach, describe, expect, it, vi } from 'vitest';

const { execMock } = vi.hoisted(() => ({
    execMock: vi.fn(),
}));

vi.mock('child_process', () => ({
    exec: execMock,
}));

import { TOOL_FETCH_WEBPAGE, TOOL_RUN_LINUX, ToolExecutor } from '../../../plugins/aicoder/aicoder.tools.js';

describe('ToolExecutor', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        vi.unstubAllGlobals();
    });

    it('dispatches execute to supported tools and reports unsupported tools', async () => {
        execMock.mockImplementation((_command: string, _options: { cwd: string }, callback: (error: null, result: { stdout: string; stderr: string }) => void) => {
            callback(null, { stdout: 'ok', stderr: '' });
        });
        vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ text: vi.fn().mockResolvedValue('<html></html>') }));

        await expect(ToolExecutor.execute('/workspace', { name: TOOL_RUN_LINUX, arguments: { command: 'pwd' } })).resolves.toContain('"exit_code":0');
        await expect(ToolExecutor.execute('/workspace', { name: TOOL_FETCH_WEBPAGE, arguments: { url: 'https://example.com' } })).resolves.toContain('<html></html>');
        await expect(ToolExecutor.execute('/workspace', { name: 'missing', arguments: {} })).resolves.toContain('Unsupported tool: missing');
    });

    it('runs commands and reports both success and failure payloads', async () => {
        execMock.mockImplementationOnce((_command: string, _options: { cwd: string }, callback: (error: null, result: { stdout: string; stderr: string }) => void) => {
            callback(null, { stdout: 'hello', stderr: '' });
        });

        await expect((ToolExecutor as any).runCommand('/workspace', 'echo hello')).resolves.toBe(JSON.stringify({
            command: 'echo hello',
            stdout: 'hello',
            stderr: '',
            exit_code: 0,
        }));

        execMock.mockImplementationOnce((_command: string, _options: { cwd: string }, callback: (error: any) => void) => {
            const error = new Error('boom') as Error & { stdout: string; stderr: string; code: number };
            error.stdout = 'partial';
            error.stderr = 'bad';
            error.code = 9;
            callback(error);
        });

        await expect((ToolExecutor as any).runCommand('/workspace', 'bad')).resolves.toBe(JSON.stringify({
            command: 'bad',
            stdout: 'partial',
            stderr: 'bad',
            exit_code: 9,
        }));
    });

    it('fetches webpages and reports fetch failures', async () => {
        vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ text: vi.fn().mockResolvedValue('content') }));

        await expect((ToolExecutor as any).fetchWebpage('https://example.com')).resolves.toBe(JSON.stringify({
            url: 'https://example.com',
            content: 'content',
        }));

        vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('offline')));

        await expect((ToolExecutor as any).fetchWebpage('https://example.com')).resolves.toBe(JSON.stringify({
            error: 'Failed to fetch URL: offline',
        }));
    });
});