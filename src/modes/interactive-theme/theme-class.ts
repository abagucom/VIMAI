import type { SourceInfo } from "../../system-telemetry/source-info.js";
import { bgAnsi, fgAnsi } from "../../interactive-selectors-settings/theme-color-utils.js";
import type { ColorMode, ThemeBg, ThemeColor } from "./theme-types.js";

export class Theme {
	readonly name?: string;
	readonly sourcePath?: string;
	sourceInfo?: SourceInfo;
	readonly mode: ColorMode;
	private fgColors: Map<ThemeColor, string>;
	private bgColors: Map<ThemeBg, string>;

	constructor(
		fgColors: Record<ThemeColor, string | number> = {} as any,
		bgColors: Record<ThemeBg, string | number> = {} as any,
		mode: ColorMode = "truecolor",
		options: { name?: string; sourcePath?: string; sourceInfo?: SourceInfo } = {},
	) {
		this.name = options.name;
		this.sourcePath = options.sourcePath;
		this.sourceInfo = options.sourceInfo;
		this.mode = mode;
		this.fgColors = new Map();
		for (const [key, value] of Object.entries(fgColors || {}) as [ThemeColor, string | number][]) {
			this.fgColors.set(key, fgAnsi(value, mode));
		}
		this.bgColors = new Map();
		for (const [key, value] of Object.entries(bgColors || {}) as [ThemeBg, string | number][]) {
			this.bgColors.set(key, bgAnsi(value, mode));
		}
	}

	fg(color: ThemeColor, text: string): string {
		const ansi = this.fgColors.get(color);
		return ansi ? `${ansi}${text}\x1b[39m` : text;
	}

	bg(color: ThemeBg, text: string): string {
		const ansi = this.bgColors.get(color);
		return ansi ? `${ansi}${text}\x1b[49m` : text;
	}

	bold(text: string): string {
		return `\x1b[1m${text}\x1b[22m`;
	}

	italic(text: string): string {
		return `\x1b[3m${text}\x1b[23m`;
	}

	underline(text: string): string {
		return `\x1b[4m${text}\x1b[24m`;
	}

	inverse(text: string): string {
		return `\x1b[7m${text}\x1b[27m`;
	}

	get(color: ThemeColor): string {
		return this.fgColors.get(color) ?? "";
	}

	getBg(color: ThemeBg): string {
		return this.bgColors.get(color) ?? "";
	}
}
