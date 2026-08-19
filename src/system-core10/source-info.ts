export interface SourceInfo {
	type: "builtin" | "extension" | "user" | "project";
	path?: string;
	source?: string;
	baseDir?: string;
}

export function createSyntheticSourceInfo(pathOrType?: string, options?: any): SourceInfo {
	if (typeof options === "object" && options !== null) {
		return {
			type: options.source ?? "builtin",
			path: pathOrType,
			source: options.source,
			baseDir: options.baseDir,
		};
	}
	const type = (pathOrType === "extension" || pathOrType === "user" || pathOrType === "project") ? pathOrType : "builtin";
	return { type, path: pathOrType };
}
