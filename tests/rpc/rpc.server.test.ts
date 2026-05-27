import { registerMirroredSourceTest } from '../support/mirrored-source-test.js';
import { afterEach, describe, expect, it, vi } from 'vitest';

const SOURCE_PATH = 'src/rpc/rpc.server.ts';

registerMirroredSourceTest(SOURCE_PATH);

const agentMainMock = vi.fn(async () => undefined);

vi.mock('../../src/main.js', () => ({
	main: agentMainMock,
}));

describe('RpcServer', () => {
	afterEach(() => {
		agentMainMock.mockClear();
		vi.restoreAllMocks();
	});

	it('starts the agent RPC mode in the provided cwd', async () => {
		const chdirSpy = vi.spyOn(process, 'chdir').mockImplementation(() => undefined);
		const { RpcServer } = await import('../../src/rpc/rpc.server.js');

		new RpcServer('/tmp/vimai-rpc').start();
		await Promise.resolve();

		expect(chdirSpy).toHaveBeenCalledWith('/tmp/vimai-rpc');
		expect(agentMainMock).toHaveBeenCalledWith(['--mode', 'rpc']);
	});
});