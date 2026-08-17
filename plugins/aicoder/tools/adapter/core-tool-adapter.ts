import type { ToolDefinition } from '../../../../src/core/plugins/extensions/types/core/types.js';
import type { Static, TSchema } from '@earendil-works/vimai-ai';

const LEGACY_TOOL_CALL_ID = 'legacy-aicoder-tool';

type JsonPrimitive = string | number | boolean | null;
export type LegacyJsonValue = JsonPrimitive | LegacyJsonObject | LegacyJsonValue[];
export type LegacyJsonObject = { [key: string]: LegacyJsonValue };

type LegacyToolContentBlock = {
	type: string;
	text?: string;
	data?: string;
	mimeType?: string;
};

type LegacyToolResult = {
	content: LegacyToolContentBlock[];
	details?: LegacyJsonValue;
};

export interface LegacyToolDefinition {
	type: 'function';
	function: {
		name: string;
		description: string;
		parameters: LegacyJsonObject;
	};
}

export type LegacyToolCallArguments = LegacyJsonObject;

function extractTextContent(content: readonly LegacyToolContentBlock[]): string {
	return content
		.filter((block) => block.type === 'text' && typeof block.text === 'string')
		.map((block) => block.text ?? '')
		.join('\n');
}

function serializeLegacyToolResult(result: LegacyToolResult): string {
	const payload: LegacyJsonObject = {
		content: extractTextContent(result.content),
		contentBlocks: result.content as LegacyJsonValue,
	};

	if (result.details !== undefined) {
		payload.details = result.details;
	}

	return JSON.stringify(payload);
}

function serializeLegacyToolError(error: Error | { message?: string } | string | number | boolean | null | undefined): string {
	const message = error instanceof Error ? error.message : typeof error === 'object' && error?.message ? error.message : String(error);
	return JSON.stringify({ error: message });
}

export function toLegacyToolDefinition<TParams extends TSchema, TDetails, TState>(
	definition: ToolDefinition<TParams, TDetails, TState>,
): LegacyToolDefinition {
	return {
		type: 'function',
		function: {
			name: definition.name,
			description: definition.description,
			parameters: definition.parameters as unknown as LegacyJsonObject,
		},
	};
}

export async function executeLegacyTool<TParams extends TSchema, TDetails, TState>(
	definition: ToolDefinition<TParams, TDetails, TState>,
	input: Static<TParams>,
): Promise<string> {
	try {
		const result = await definition.execute(
			LEGACY_TOOL_CALL_ID,
			input,
			undefined,
			undefined,
			undefined as never,
		);
		return serializeLegacyToolResult({
			content: result.content as LegacyToolContentBlock[],
			details: result.details as LegacyJsonValue | undefined,
		});
	} catch (error) {
		return serializeLegacyToolError(error as Error | { message?: string } | string | number | boolean | null | undefined);
	}
}