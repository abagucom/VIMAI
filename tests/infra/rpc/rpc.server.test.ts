import { registerMirroredSourceTest } from '../support/harness/mirrored-source-test.js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createAgentModeHarness } from '../support/harness/agent-mode-harness.js';

const SOURCE_PATH = 'src/modes/rpc/rpc.server.ts';

registerMirroredSourceTest(SOURCE_PATH);

const { runMock, appConstructorMock } = vi.hoisted(() => {
	const runMock = vi.fn();
	const appConstructorMock = vi.fn(function () {
		return { run: runMock };
	});
	return { runMock, appConstructorMock };
});

vi.mock( '../../../src/app/core/entry/app.js', () => ({
	VimaiApp: vi.fn().mockImplementation(appConstructorMock),
}));

describe('RpcServer', () => {
	beforeEach(() => {
		vi.resetModules();
		runMock.mockClear();
		appConstructorMock.mockClear();
	});

	afterEach(() => {
		vi.restoreAllMocks();
	});

	it('starts VimaiApp in the provided cwd', async () => {
		const harness = await createAgentModeHarness('rpc-server');
		try {
			const chdirSpy = vi.spyOn(process, 'chdir').mockImplementation(() => undefined);
			const { RpcServer } = await import('../../src/modes/rpc/rpc.server.js');

			new RpcServer(harness.cwd).start();

			expect(chdirSpy).toHaveBeenCalledWith(harness.cwd);
			expect(appConstructorMock).toHaveBeenCalledWith(harness.cwd);
			expect(runMock).toHaveBeenCalled();
		} finally {
			await harness.cleanup();
		}
	});
});