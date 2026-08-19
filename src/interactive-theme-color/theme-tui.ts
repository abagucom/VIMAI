import {
	type EditorTheme,
	type MarkdownTheme,
	type SelectListTheme,
	type SettingsListTheme,
} from "@earendil-works/vimai-tui";
import chalk from "chalk";
import { highlight, supportsLanguage } from "../utils-text-highlight/syntax-highlight.js";
import { theme } from "./theme.js";
import type { Theme } from "../modes/interactive-theme/theme-class.js";

type CliHighlightTheme = Record<string, (s: string) => string>;

let cachedHighlightThemeFor: Theme | undefined;
let cachedCliHighlightTheme: CliHighlightTheme | undefined;

function buildCliHighlightTheme(t: Theme): CliHighlightTheme {
	return {
		keyword: (s: string) => t.fg("syntaxKeyword" as any, s),
		built_in: (s: string) => t.fg("syntaxType" as any, s),
		literal: (s: string) => t.fg("syntaxNumber" as any, s),
		number: (s: string) => t.fg("syntaxNumber" as any, s),
		string: (s: string) => t.fg("syntaxString" as any, s),
		comment: (s: string) => t.fg("syntaxComment" as any, s),
		function: (s: string) => t.fg("syntaxFunction" as any, s),
		title: (s: string) => t.fg("syntaxFunction" as any, s),
		class: (s: string) => t.fg("syntaxType" as any, s),
		type: (s: string) => t.fg("syntaxType" as any, s),
		attr: (s: string) => t.fg("syntaxVariable" as any, s),
		variable: (s: string) => t.fg("syntaxVariable" as any, s),
		params: (s: string) => t.fg("syntaxVariable" as any, s),
		operator: (s: string) => t.fg("syntaxOperator" as any, s),
		punctuation: (s: string) => t.fg("syntaxPunctuation" as any, s),
	};
}

function getCliHighlightTheme(t: Theme): CliHighlightTheme {
	if (cachedHighlightThemeFor !== t || !cachedCliHighlightTheme) {
		cachedHighlightThemeFor = t;
		cachedCliHighlightTheme = buildCliHighlightTheme(t);
	}
	return cachedCliHighlightTheme;
}

export function highlightCode(code: string, lang?: string): string[] {
	const validLang = lang && supportsLanguage(lang) ? lang : undefined;
	if (!validLang) {
		return code.split("\n").map((line) => theme.fg("mdCodeBlock" as any, line));
	}
	const opts = {
		language: validLang,
		ignoreIllegals: true,
		theme: getCliHighlightTheme(theme),
	};
	try {
		return highlight(code, opts).split("\n");
	} catch {
		return code.split("\n");
	}
}

export function getLanguageFromPath(filePath: string): string | undefined {
	const ext = filePath.split(".").pop()?.toLowerCase();
	if (!ext) return undefined;

	const extToLang: Record<string, string> = {
		ts: "typescript",
		tsx: "typescript",
		js: "javascript",
		jsx: "javascript",
		mjs: "javascript",
		cjs: "javascript",
		py: "python",
		rb: "ruby",
		rs: "rust",
		go: "go",
		java: "java",
		kt: "kotlin",
		swift: "swift",
		c: "c",
		h: "c",
		cpp: "cpp",
		cc: "cpp",
		cxx: "cpp",
		hpp: "cpp",
		cs: "csharp",
		php: "php",
		sh: "bash",
		bash: "bash",
		zsh: "bash",
		fish: "fish",
		ps1: "powershell",
		sql: "sql",
		html: "html",
		htm: "html",
		css: "css",
		scss: "scss",
		sass: "sass",
		less: "less",
		json: "json",
		yaml: "yaml",
		yml: "yaml",
		toml: "toml",
		xml: "xml",
		md: "markdown",
		markdown: "markdown",
		dockerfile: "dockerfile",
		makefile: "makefile",
		cmake: "cmake",
		lua: "lua",
		perl: "perl",
		r: "r",
		scala: "scala",
		clj: "clojure",
		ex: "elixir",
		exs: "elixir",
		erl: "erlang",
		hs: "haskell",
		ml: "ocaml",
		vim: "vim",
		graphql: "graphql",
		proto: "protobuf",
		tf: "hcl",
		hcl: "hcl",
	};

	return extToLang[ext];
}

export function getMarkdownTheme(): MarkdownTheme {
	return {
		heading: (text: string) => theme.fg("mdHeading" as any, text),
		link: (text: string) => theme.fg("mdLink" as any, text),
		linkUrl: (text: string) => theme.fg("mdLinkUrl" as any, text),
		code: (text: string) => theme.fg("mdCode" as any, text),
		codeBlock: (text: string) => theme.fg("mdCodeBlock" as any, text),
		codeBlockBorder: (text: string) => theme.fg("mdCodeBlockBorder" as any, text),
		quote: (text: string) => theme.fg("mdQuote" as any, text),
		quoteBorder: (text: string) => theme.fg("mdQuoteBorder" as any, text),
		hr: (text: string) => theme.fg("mdHr" as any, text),
		listBullet: (text: string) => theme.fg("mdListBullet" as any, text),
		bold: (text: string) => theme.bold(text),
		italic: (text: string) => theme.italic(text),
		underline: (text: string) => theme.underline(text),
		strikethrough: (text: string) => chalk.strikethrough(text),
		highlightCode: (code: string, lang?: string): string[] => {
			const validLang = lang && supportsLanguage(lang) ? lang : undefined;
			if (!validLang) {
				return code.split("\n").map((line) => theme.fg("mdCodeBlock" as any, line));
			}
			const opts = {
				language: validLang,
				ignoreIllegals: true,
				theme: getCliHighlightTheme(theme),
			};
			try {
				return highlight(code, opts).split("\n");
			} catch {
				return code.split("\n").map((line) => theme.fg("mdCodeBlock" as any, line));
			}
		},
	};
}

export function getSelectListTheme(): SelectListTheme {
	return {
		selectedPrefix: (text: string) => theme.fg("accent", text),
		selectedText: (text: string) => theme.fg("accent", text),
		description: (text: string) => theme.fg("muted", text),
		scrollInfo: (text: string) => theme.fg("muted", text),
		noMatch: (text: string) => theme.fg("muted", text),
	};
}

export function getEditorTheme(): EditorTheme {
	return {
		borderColor: (text: string) => theme.fg("border" as any, text),
		selectList: getSelectListTheme(),
	};
}

export function getSettingsListTheme(): SettingsListTheme {
	return {
		label: (text: string, selected: boolean) => (selected ? theme.fg("accent", text) : text),
		value: (text: string, selected: boolean) => (selected ? theme.fg("accent", text) : theme.fg("muted", text)),
		description: (text: string) => theme.fg("muted" as any, text),
		cursor: theme.fg("accent", "→ "),
		hint: (text: string) => theme.fg("muted" as any, text),
	};
}
