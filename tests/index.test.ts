import { registerMirroredSourceTest } from './support/mirrored-source-test.js';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const SOURCE_PATH = 'src/index.ts';

registerMirroredSourceTest(SOURCE_PATH);

const runMock = vi.fn();
const appConstructorMock = vi.fn(() => ({ run: runMock }));
const agentMainMock = vi.fn(async () => undefined);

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
		runMock.mockClear();
		appConstructorMock.mockClear();
		agentMainMock.mockClear();
	});

	it('launches the editor by default', async () => {
		const { runCli } = await import('../src/index.js');

		await runCli([]);

		expect(agentMainMock).not.toHaveBeenCalled();
		expect(appConstructorMock).toHaveBeenCalledWith(process.cwd());
		expect(runMock).toHaveBeenCalledTimes(1);
	});

	it('routes explicit agent invocations to the coding-agent CLI', async () => {
		const { runCli } = await import('../src/index.js');

		await runCli(['--agent', '--mode', 'interactive']);

		expect(agentMainMock).toHaveBeenCalledWith(['--mode', 'interactive']);
		expect(appConstructorMock).not.toHaveBeenCalled();
	});

	it('routes package commands to the coding-agent CLI', async () => {
		const { runCli } = await import('../src/index.js');

		await runCli(['install', 'npm:@scope/example']);

		expect(agentMainMock).toHaveBeenCalledWith(['install', 'npm:@scope/example']);
		expect(appConstructorMock).not.toHaveBeenCalled();
	});
});