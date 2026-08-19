import { registerMirroredSourceTest } from '../../infra/harness/mirrored-source-test.js';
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

vi.mock( '../../../src/app/core/entry/app.js', () => ({
	VimaiApp: vi.fn().mockImplementation(appConstructorMock),
}));



vi.mock( '../../../src/core/system/services/diagnostics/part1/timings.js', () => ({
	time: vi.fn(),
	printTimings: vi.fn(),
	resetTimings: vi.fn(),
}));

vi.mock( '../../../src/app/core/types/migrations.js', () => ({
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

	it('launches VimaiApp UI', async () => {
		const { runCli } = await import('../../../packages/agent/src/index.js');

		await runCli();

		expect(appConstructorMock).toHaveBeenCalled();
		expect(runMock).toHaveBeenCalled();
	}, 15000);
});