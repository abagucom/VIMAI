import { statSync } from "node:fs";
import { join, resolve, sep } from "node:path";
import { CONFIG_DIR_NAME } from "../app/app-entry/config.js";
import type { PathMetadata } from "../plugins-core6/package-manager.js";
import type { Extension } from "../../packages/agent/src/agent-core/types.js";
import { createSourceInfo, type SourceInfo } from "../system-core10/source-info.js";

export function isUnderPath(target: string, root: string): boolean {
	const normalizedRoot = resolve(root);
	if (target === normalizedRoot) return true;
	const prefix = normalizedRoot.endsWith(sep) ? normalizedRoot : `${normalizedRoot}${sep}`;
	return target.startsWith(prefix);
}

export function getDefaultSourceInfoForPath(filePath: string, agentDir: string, cwd: string): SourceInfo {
	if (filePath.startsWith("<") && filePath.endsWith(">")) {
		return {
			path: filePath,
			source: filePath.slice(1, -1).split(":")[0] || "temporary",
			scope: "temporary",
			origin: "top-level",
		};
	}

	const normalizedPath = resolve(filePath);
	const agentRoots = [
		join(agentDir, "skills"),
		join(agentDir, "prompts"),
		join(agentDir, "themes"),
		join(agentDir, "extensions"),
	];
	const projectRoots = [
		join(cwd, CONFIG_DIR_NAME, "skills"),
		join(cwd, CONFIG_DIR_NAME, "prompts"),
		join(cwd, CONFIG_DIR_NAME, "themes"),
		join(cwd, CONFIG_DIR_NAME, "extensions"),
	];

	for (const root of agentRoots) {
		if (isUnderPath(normalizedPath, root)) {
			return { path: filePath, source: "local", scope: "user", origin: "top-level", baseDir: root };
		}
	}

	for (const root of projectRoots) {
		if (isUnderPath(normalizedPath, root)) {
			return { path: filePath, source: "local", scope: "project", origin: "top-level", baseDir: root };
		}
	}

	return {
		path: filePath,
		source: "local",
		scope: "temporary",
		origin: "top-level",
		baseDir: statSync(normalizedPath).isDirectory() ? normalizedPath : resolve(normalizedPath, ".."),
	};
}

export function findSourceInfoForPath(
	resourcePath: string,
	agentDir: string,
	cwd: string,
	extraSourceInfos?: Map<string, SourceInfo>,
	metadataByPath?: Map<string, PathMetadata>,
): SourceInfo | undefined {
	if (!resourcePath) return undefined;
	if (resourcePath.startsWith("<")) return getDefaultSourceInfoForPath(resourcePath, agentDir, cwd);

	const normalizedResourcePath = resolve(resourcePath);
	if (extraSourceInfos) {
		for (const [sourcePath, sourceInfo] of extraSourceInfos.entries()) {
			const normalizedSourcePath = resolve(sourcePath);
			if (
				normalizedResourcePath === normalizedSourcePath ||
				normalizedResourcePath.startsWith(`${normalizedSourcePath}${sep}`)
			) {
				return { ...sourceInfo, path: resourcePath };
			}
		}
	}

	if (metadataByPath) {
		const exact = metadataByPath.get(normalizedResourcePath) ?? metadataByPath.get(resourcePath);
		if (exact) return createSourceInfo(resourcePath, exact);

		for (const [sourcePath, metadata] of metadataByPath.entries()) {
			const normalizedSourcePath = resolve(sourcePath);
			if (
				normalizedResourcePath === normalizedSourcePath ||
				normalizedResourcePath.startsWith(`${normalizedSourcePath}${sep}`)
			) {
				return createSourceInfo(resourcePath, metadata);
			}
		}
	}

	return undefined;
}

export function applyExtensionSourceInfo(
	extensions: Extension[],
	metadataByPath: Map<string, PathMetadata>,
	agentDir: string,
	cwd: string,
): void {
	for (const extension of extensions) {
		extension.sourceInfo =
			findSourceInfoForPath(extension.path, agentDir, cwd, undefined, metadataByPath) ??
			getDefaultSourceInfoForPath(extension.path, agentDir, cwd);
		for (const command of extension.commands.values()) {
			command.sourceInfo = extension.sourceInfo;
		}
		for (const tool of extension.tools.values()) {
			tool.sourceInfo = extension.sourceInfo;
		}
	}
}

export function detectExtensionConflicts(extensions: Extension[]): Array<{ path: string; message: string }> {
	const conflicts: Array<{ path: string; message: string }> = [];
	const toolOwners = new Map<string, string>();
	const flagOwners = new Map<string, string>();

	for (const ext of extensions) {
		for (const toolName of ext.tools.keys()) {
			const existingOwner = toolOwners.get(toolName);
			if (existingOwner && existingOwner !== ext.path) {
				conflicts.push({ path: ext.path, message: `Tool "${toolName}" conflicts with ${existingOwner}` });
			} else {
				toolOwners.set(toolName, ext.path);
			}
		}

		for (const flagName of ext.flags.keys()) {
			const existingOwner = flagOwners.get(flagName);
			if (existingOwner && existingOwner !== ext.path) {
				conflicts.push({ path: ext.path, message: `Flag "--${flagName}" conflicts with ${existingOwner}` });
			} else {
				flagOwners.set(flagName, ext.path);
			}
		}
	}

	return conflicts;
}
