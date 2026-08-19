export interface PathMetadata {
	source: string;
	path?: string;
	origin?: string;
	scope?: string;
	baseDir?: string;
	[key: string]: any;
}

export interface ResolvedResource {
	path: string;
	source: string;
}

export interface ResolvedPaths {
	extensions: ResolvedResource[];
	skills: ResolvedResource[];
	prompts: ResolvedResource[];
	themes: ResolvedResource[];
}

export interface PackageManagerOptions {
	cwd: string;
	agentDir?: string;
	settingsManager?: any;
}

export class PackageManager {
	constructor(private options?: PackageManagerOptions) { void this.options; }

	async resolve(): Promise<ResolvedPaths> {
		return {
			extensions: [],
			skills: [],
			prompts: [],
			themes: [],
		};
	}

	async install(_pkg: string): Promise<void> {}
	async uninstall(_pkg: string): Promise<void> {}
	async list(): Promise<string[]> {
		return [];
	}
}
