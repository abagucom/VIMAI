import { registerMirroredSourceTest } from '../support/mirrored-source-test.js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createAgentModeHarness } from '../support/agent-mode-harness.js';

const SOURCE_PATH = 'src/rpc/rpc.server.ts';

registerMirroredSourceTest(SOURCE_PATH);

const agentMainMock = vi.fn(async () => undefined);

vi.mock('../../src/main.js', () => ({
	main: agentMainMock,
}));

describe('RpcServer', () => {
	beforeEach(() => {
		vi.resetModules();
	});

	afterEach(() => {
		agentMainMock.mockClear();
		vi.restoreAllMocks();
	});

	it('starts the agent RPC mode in the provided cwd', async () => {
		const harness = await createAgentModeHarness('rpc-server');
		try {
			const chdirSpy = vi.spyOn(process, 'chdir').mockImplementation(() => undefined);
			const { RpcServer } = await import('../../src/rpc/rpc.server.js');

			new RpcServer(harness.cwd).start();
			await new Promise((resolve) => setTimeout(resolve, 0));

			expect(chdirSpy).toHaveBeenCalledWith(harness.cwd);
			expect(agentMainMock).toHaveBeenCalledWith(['--mode', 'rpc']);
		} finally {
			await harness.cleanup();
		}
	});
});