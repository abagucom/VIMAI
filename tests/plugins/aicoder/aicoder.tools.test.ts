import { beforeEach, describe, expect, it, vi } from 'vitest';

const { spawnMock } = vi.hoisted(() => ({
    spawnMock: vi.fn(),
}));

vi.mock('child_process', () => ({
    spawn: spawnMock,
}));

import { TOOL_FETCH_WEBPAGE, TOOL_RUN_LINUX, ToolExecutor } from '../../../plugins/aicoder/aicoder.tools.js';

describe('ToolExecutor', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        vi.unstubAllGlobals();
    });

    it('dispatches execute to supported tools and reports unsupported tools', async () => {
        const mockChild = {
            stdout: { on: vi.fn() },
            stderr: { on: vi.fn() },
            on: vi.fn((event: string, cb: any) => {
                if (event === 'close') cb(0);
            })
        };
        spawnMock.mockReturnValue(mockChild);
        vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ text: vi.fn().mockResolvedValue('<html></html>') }));

        await expect(ToolExecutor.execute('/workspace', { name: TOOL_RUN_LINUX, arguments: { command: 'pwd' } })).resolves.toContain('"exit_code":0');
        await expect(ToolExecutor.execute('/workspace', { name: TOOL_FETCH_WEBPAGE, arguments: { url: 'https://example.com' } })).resolves.toContain('<html></html>');
        await expect(ToolExecutor.execute('/workspace', { name: 'missing', arguments: {} })).resolves.toContain('Unsupported tool: missing');
    });

    it('runs commands and reports both success and failure payloads', async () => {
        const mockSuccessChild = {
            stdout: { on: vi.fn((event: string, cb: any) => cb(Buffer.from('hello'))) },
            stderr: { on: vi.fn() },
            on: vi.fn((event: string, cb: any) => {
                if (event === 'close') setTimeout(() => cb(0), 10);
            })
        };
        
        spawnMock.mockReturnValueOnce(mockSuccessChild);

        await expect((ToolExecutor as any).runCommand('/workspace', 'echo hello')).resolves.toBe(JSON.stringify({
            command: 'echo hello',
            output: 'hello',
            exit_code: 0,
        }));

        const mockErrorChild = {
            stdout: { on: vi.fn((event: string, cb: any) => cb(Buffer.from('partial'))) },
            stderr: { on: vi.fn((event: string, cb: any) => cb(Buffer.from('bad'))) },
            on: vi.fn((event: string, cb: any) => {
                if (event === 'close') setTimeout(() => cb(9), 10);
            })
        };

        spawnMock.mockReturnValueOnce(mockErrorChild);

        await expect((ToolExecutor as any).runCommand('/workspace', 'bad')).resolves.toBe(JSON.stringify({
            command: 'bad',
            output: 'partialbad',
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