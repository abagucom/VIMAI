export function stripFrontmatter(content: string) { return content; }
export function parseFrontmatter<T = any>(content: string): { frontmatter: T, body: string } { return { frontmatter: {} as T, body: content }; }
