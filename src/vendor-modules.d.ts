declare module "glob" {
	export interface GlobOptions {
		cwd?: string;
		absolute?: boolean;
		dot?: boolean;
		nodir?: boolean;
		ignore?: string | readonly string[];
	}

	export function glob(pattern: string, options?: GlobOptions): Promise<string[]>;
	export function globSync(pattern: string, options?: GlobOptions): string[];
}

declare module "simple-git" {
	export interface FileStatusResult {
		path: string;
		index: string;
		working_dir: string;
		from?: string;
	}

	export interface StatusResult {
		files: FileStatusResult[];
		ahead: number;
		behind: number;
		current?: string;
		tracking?: string;
	}

	export interface BranchSummary {
		all: string[];
		current?: string;
	}

	export interface SimpleGitOptions {
		baseDir?: string;
	}

	export interface SimpleGit {
		status(): Promise<StatusResult>;
		branch(args?: readonly string[]): Promise<BranchSummary>;
		add(paths: string | readonly string[]): Promise<unknown>;
		reset(args: readonly string[]): Promise<unknown>;
		commit(message: string): Promise<unknown>;
		push(): Promise<unknown>;
		pull(): Promise<unknown>;
		fetch(): Promise<unknown>;
		checkout(branch: string): Promise<unknown>;
		diff(args?: readonly string[]): Promise<string>;
		raw(args: readonly string[]): Promise<string>;
	}

	export function simpleGit(baseDirOrOptions?: string | Partial<SimpleGitOptions>): SimpleGit;
}