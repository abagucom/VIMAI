import { canonicalizePath, resolvePath } from "../utils/fs/paths.ts";
import type { EventBus } from "../system-core3/event-bus.js";
import { loadExtensionFromFactory } from "../../packages/tui/src/widget-components/loader.js";
import type { Extension, ExtensionFactory, ExtensionRuntime } from "../../packages/agent/src/agent-core/types.js";
import type { PathMetadata } from "../plugins-core6/package-manager.js";

export function resolveResourcePath(p: string, cwd: string): string {
	return resolvePath(p, cwd, { trim: true });
}

export function mergePaths(primary: string[], additional: string[], cwd: string): string[] {
	const merged: string[] = [];
	const seen = new Set<string>();
	for (const p of [...primary, ...additional]) {
		const resolved = resolveResourcePath(p, cwd);
		const canonicalPath = canonicalizePath(resolved);
		if (seen.has(canonicalPath)) continue;
		seen.add(canonicalPath);
		merged.push(resolved);
	}
	return merged;
}

export function normalizeExtensionPaths(
	entries: Array<{ path: string; metadata: PathMetadata }>,
	cwd: string,
): Array<{ path: string; metadata: PathMetadata }> {
	return entries.map((entry) => {
		const metadata = entry.metadata.baseDir
			? { ...entry.metadata, baseDir: resolveResourcePath(entry.metadata.baseDir, cwd) }
			: entry.metadata;
		return { path: resolveResourcePath(entry.path, cwd), metadata };
	});
}

export async function loadExtensionFactories(
	extensionFactories: ExtensionFactory[],
	cwd: string,
	eventBus: EventBus,
	runtime: ExtensionRuntime,
): Promise<{
	extensions: Extension[];
	errors: Array<{ path: string; error: string }>;
}> {
	const extensions: Extension[] = [];
	const errors: Array<{ path: string; error: string }> = [];
	for (const [index, factory] of extensionFactories.entries()) {
		const extensionPath = `<inline:${index + 1}>`;
		try {
			const extension = await loadExtensionFromFactory(factory, cwd, eventBus, runtime, extensionPath);
			extensions.push(extension);
		} catch (error) {
			const message = error instanceof Error ? error.message : "failed to load extension";
			errors.push({ path: extensionPath, error: message });
		}
	}
	return { extensions, errors };
}
