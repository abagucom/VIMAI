import { mkdir, writeFile } from 'node:fs/promises';
import { dirname } from 'node:path';
import { describe, expect, it } from 'vitest';
import { registerMirroredSourceTest } from '../../support/harness/mirrored-source-test.js';
import { createAgentModeHarness } from '../../support/harness/agent-mode-harness.js';

const SOURCE_PATH = 'src/modes/interactive/components/tool-execution.ts';

registerMirroredSourceTest(SOURCE_PATH);

function toRenderableDetails(details: unknown): object | undefined {
	return details && typeof details === 'object' ? details : undefined;
}

describe('ToolExecutionComponent', () => {
	it('renders edit tool calls and diffs through the shared harness', async () => {
		const harness = await createAgentModeHarness('tool-render-edit');
		try {
			const filePath = harness.resolve('notes', 'edit-target.txt');
			await mkdir(dirname(filePath), { recursive: true });
			await writeFile(filePath, 'alpha\n', 'utf-8');

			const runtime = harness.createLegacyRuntime();
			const editTool = runtime.agentSession.getToolDefinition('edit');
			if (!editTool) {
				throw new Error('Missing edit tool definition');
			}

			const args = {
				path: filePath,
				edits: [{ oldText: 'alpha', newText: 'beta' }],
			};
			const result = await editTool.execute('tool-render-edit', args, undefined, undefined, undefined as never);
			const rendered = harness.renderToolExecution({
				toolName: 'edit',
				toolCallId: 'tool-render-edit',
				args,
				executionStarted: true,
				argsComplete: true,
				result: {
					content: result.content,
					details: toRenderableDetails(result.details),
					isError: false,
				},
			});
			const compactText = rendered.text.replace(/\s+/g, '');

			expect(rendered.text).toContain('edit');
			expect(compactText).toContain('edit-target.txt');
			expect(rendered.text).toContain('alpha');
			expect(rendered.text).toContain('beta');
		} finally {
			await harness.cleanup();
		}
	});

	it('renders expanded read tool output through the shared harness', async () => {
		const harness = await createAgentModeHarness('tool-render-read');
		try {
			const filePath = harness.resolve('notes', 'read-target.txt');
			await mkdir(dirname(filePath), { recursive: true });
			await writeFile(filePath, 'line one\nline two\nline three\n', 'utf-8');

			const runtime = harness.createLegacyRuntime({ persisted: true });
			const readTool = runtime.agentSession.getToolDefinition('read');
			if (!readTool) {
				throw new Error('Missing read tool definition');
			}

			const args = {
				path: filePath,
				offset: 1,
				limit: 2,
			};
			const result = await readTool.execute('tool-render-read', args, undefined, undefined, undefined as never);
			const rendered = harness.renderToolExecution({
				toolName: 'read',
				toolCallId: 'tool-render-read',
				args,
				executionStarted: true,
				argsComplete: true,
				expanded: true,
				result: {
					content: result.content,
					details: toRenderableDetails(result.details),
					isError: false,
				},
			});
			const compactText = rendered.text.replace(/\s+/g, '');

			expect(rendered.text).toContain('read');
			expect(compactText).toContain('read-target.txt');
			expect(rendered.text).toContain('line one');
			expect(rendered.text).toContain('line two');
			expect(rendered.text).toContain('1-2');
		} finally {
			await harness.cleanup();
		}
	});
});