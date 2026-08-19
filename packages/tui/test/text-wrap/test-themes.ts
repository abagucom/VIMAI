import { type MarkdownTheme } from "../../src/markdown-components/markdown.ts";
export type EditorTheme = any;
import { type SelectListTheme } from "../../src/widget-components/select-list.ts";
import { Chalk } from "chalk";

const chalk = new Chalk({ level: 3 });

const identity = (text: string) => text;

export const defaultEditorTheme: EditorTheme = {
	borderColor: identity,
	selectList: {},
} as any;

export const defaultMarkdownTheme: MarkdownTheme = {
	heading: (t: string) => chalk.cyan(t),
	link: (t: string) => chalk.blue(t),
	linkUrl: (t: string) => chalk.gray(t),
	code: (t: string) => chalk.yellow(t),
	codeBlock: (t: string) => t,
	codeBlockBorder: (t: string) => chalk.gray(t),
	quote: (t: string) => chalk.italic(t),
	quoteBorder: (t: string) => chalk.gray(t),
	hr: (t: string) => chalk.gray(t),
	listBullet: (t: string) => t,
	bold: (t: string) => chalk.bold(t),
	italic: (t: string) => chalk.italic(t),
	strikethrough: (t: string) => chalk.strikethrough(t),
	underline: (t: string) => chalk.underline(t),
} as any;

export { type MarkdownTheme, type SelectListTheme };
