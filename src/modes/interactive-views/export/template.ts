import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";

export const TEMPLATE_JS_FILES = [
	"template-data.js",
	"template-markdown.js",
	"template-components.js",
	"template-tree.js",
	"template-render.js",
	"template-interaction.js",
	"template-autonav.js",
	"template-init.js",
];

export function loadTemplateJs(templateDir: string): string {
	return TEMPLATE_JS_FILES.map((file) => {
		const candidates = [
			join(templateDir, file),
			join(dirname(templateDir), "export-html-scripts-data", file),
			join(dirname(templateDir), "export-html-scripts-render", file),
		];
		for (const path of candidates) {
			if (existsSync(path)) {
				return readFileSync(path, "utf-8");
			}
		}
		return "";
	}).join("\n");
}
