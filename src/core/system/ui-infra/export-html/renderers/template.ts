import { readFileSync } from "node:fs";
import { join } from "node:path";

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
	return TEMPLATE_JS_FILES.map((file) => readFileSync(join(templateDir, file), "utf-8")).join("\n");
}
