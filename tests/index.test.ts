import { registerMirroredSourceTest } from './support/mirrored-source-test.js';
import { createAgentModeHarness } from './support/agent-mode-harness.js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const SOURCE_PATH = 'src/index.ts';

registerMirroredSourceTest(SOURCE_PATH);

const { runMock, appConstructorMock, agentMainMock } = vi.hoisted(() => {
	const runMock = vi.fn();
	const appConstructorMock = vi.fn(function () {
		return { run: runMock };
	});
	const agentMainMock = vi.fn(async () => undefined);
	return { runMock, appConstructorMock, agentMainMock };
});
const originalArgv1 = process.argv[1];

vi.mock('../src/app/app.js', () => ({
	VimaiApp: vi.fn().mockImplementation(appConstructorMock),
}));

vi.mock('../src/main.js', () => ({
	main: agentMainMock,
}));

vi.mock('../src/core/timings.js', () => ({
	time: vi.fn(),
	printTimings: vi.fn(),
	resetTimings: vi.fn(),
}));

vi.mock('../src/migrations.js', () => ({
	runMigrations: vi.fn(() => ({ deprecationWarnings: [] })),
	showDeprecationWarnings: vi.fn(async () => undefined),
}));

describe('runCli', () => {
	beforeEach(() => {
		vi.resetModules();
		process.argv[1] = '/vitest-entry.js';
		runMock.mockClear();
		appConstructorMock.mockClear();
		agentMainMock.mockClear();
	});

	afterEach(() => {
		process.argv[1] = originalArgv1;
	});

	it('launches the interactive agent UI by default', async () => {
		const harness = await createAgentModeHarness('cli-default');
		const originalCwd = process.cwd();
		try {
			process.chdir(harness.cwd);
			const { runCli } = await import('../src/index.js');

			await runCli([]);

			expect(agentMainMock).toHaveBeenCalledWith([]);
			expect(appConstructorMock).not.toHaveBeenCalled();
			expect(runMock).not.toHaveBeenCalled();
		} finally {
			process.chdir(originalCwd);
			await harness.cleanup();
		}
	}, 15000);

	it('routes explicit agent invocations to the coding-agent CLI', async () => {
		const { runCli } = await import('../src/index.js');

		await runCli(['--agent', '--mode', 'interactive']);

		expect(agentMainMock).toHaveBeenCalledWith(['--mode', 'interactive']);
		expect(appConstructorMock).not.toHaveBeenCalled();
	}, 15000);

	it('routes package commands to the coding-agent CLI', async () => {
		const { runCli } = await import('../src/index.js');

		await runCli(['install', 'npm:@scope/example']);

		expect(agentMainMock).toHaveBeenCalledWith(['install', 'npm:@scope/example']);
		expect(appConstructorMock).not.toHaveBeenCalled();
	}, 15000);
});