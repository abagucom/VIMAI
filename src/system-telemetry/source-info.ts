export interface SourceInfo {
	type?: "builtin" | "extension" | "user" | "project" | string;
	path?: string;
	source?: string;
	baseDir?: string;
	scope?: string;
	[key: string]: any;
}

export function createSyntheticSourceInfo(pathOrType?: string, options?: any): SourceInfo {
	if (typeof options === "object" && options !== null) {
		return {
			type: options.source ?? "builtin",
			path: pathOrType,
			source: options.source,
			baseDir: options.baseDir,
			scope: options.scope,
		};
	}
	const type = (pathOrType === "extension" || pathOrType === "user" || pathOrType === "project") ? pathOrType : "builtin";
	return { type, path: pathOrType };
}

export const createSourceInfo = createSyntheticSourceInfo;
