import * as yaml from "js-yaml";

export function parseFrontmatter<T = Record<string, any>>(content: string): { frontmatter: T; body: string } {
	const frontmatterRegex = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?/;
	const match = content.match(frontmatterRegex);

	if (!match) {
		return { frontmatter: {} as T, body: content };
	}

	try {
		const frontmatter = (yaml.load(match[1]) || {}) as T;
		const body = content.slice(match[0].length);
		return { frontmatter, body };
	} catch {
		return { frontmatter: {} as T, body: content };
	}
}

export function stripFrontmatter(content: string): string {
	return parseFrontmatter(content).body;
}
