import path from 'path';
import fs from 'fs-extra';
import { PassThrough } from 'stream';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const { spawnMock } = vi.hoisted(() => ({
    spawnMock: vi.fn(),
}));

vi.mock('child_process', () => ({
    spawn: spawnMock,
}));

import { PluginManager } from '../../../../src/core/plugins/plugin-mgr/manager/plugin.manager.js';

describe('PluginManager', () => {
    const logPath = path.join(process.cwd(), 'temp', 'demo.log');

    beforeEach(() => {
        spawnMock.mockReset();
    });

    afterEach(async () => {
        await fs.remove(logPath);
    });

    it('queues injected events', () => {
        const manager = new PluginManager();
        manager.injectEvent('demo', { kind: 'stdout', value: 'hello' });

        expect(manager.drainEvents()).toEqual([
            { name: 'demo', message: { kind: 'stdout', value: 'hello' } },
        ]);
        expect(manager.drainEvents()).toEqual([]);
    });

    it('rejects empty plugin commands', () => {
        const manager = new PluginManager();
        expect(() => manager.startPlugin('demo', '   ')).toThrow('Empty command string');
    });

    it('captures stdout stderr and rpc events', async () => {
        const stdout = new PassThrough();
        const stderr = new PassThrough();
        const stdin = { write: vi.fn() };
        const kill = vi.fn();

        spawnMock.mockReturnValue({
            stdout,
            stderr,
            stdin,
            kill,
        });

        const manager = new PluginManager();
        manager.startPlugin('demo', 'node plugin.js');

        stdout.write('plain text\n');
        stdout.write('{"method":"ping"}\n');
        stderr.write('boom\n');
        await new Promise(resolve => setImmediate(resolve));

        expect(manager.pluginNames()).toEqual(['demo']);
        expect(manager.drainEvents()).toEqual([
            { name: 'demo', message: { kind: 'stdout', value: 'plain text' } },
            { name: 'demo', message: { kind: 'rpc', value: { method: 'ping' } } },
            { name: 'demo', message: { kind: 'stderr', value: 'boom' } },
        ]);

        manager.broadcastNotification({ method: 'refresh', params: { force: true } });
        expect(stdin.write).toHaveBeenCalledWith('{"method":"refresh","params":{"force":true}}\n');

        manager.stopAll();
        expect(kill).toHaveBeenCalled();

        const logContent = await fs.readFile(logPath, 'utf-8');
        expect(logContent).toContain('plain text');
        expect(logContent).toContain('[stderr] boom');
    });
});