import type { ColorMode, ColorValue } from "../modes/interactive-theme/theme-types.js";

export function hexToRgb(hex: string): { r: number; g: number; b: number } {
	let cleanHex = hex.replace("#", "");
	if (cleanHex.length === 3) {
		cleanHex = cleanHex
			.split("")
			.map((c) => c + c)
			.join("");
	}
	const num = Number.parseInt(cleanHex, 16);
	return {
		r: (num >> 16) & 255,
		g: (num >> 8) & 255,
		b: num & 255,
	};
}

const CUBE_VALUES = [0, 95, 135, 175, 215, 255];
const GRAY_VALUES = Array.from({ length: 24 }, (_, i) => 8 + i * 10);

function findClosestCubeIndex(value: number): number {
	let closest = 0;
	let minDiff = Math.abs(value - CUBE_VALUES[0]);
	for (let i = 1; i < CUBE_VALUES.length; i++) {
		const diff = Math.abs(value - CUBE_VALUES[i]);
		if (diff < minDiff) {
			minDiff = diff;
			closest = i;
		}
	}
	return closest;
}

function findClosestGrayIndex(gray: number): number {
	let closest = 0;
	let minDiff = Math.abs(gray - GRAY_VALUES[0]);
	for (let i = 1; i < GRAY_VALUES.length; i++) {
		const diff = Math.abs(gray - GRAY_VALUES[i]);
		if (diff < minDiff) {
			minDiff = diff;
			closest = i;
		}
	}
	return closest;
}

function colorDistance(r1: number, g1: number, b1: number, r2: number, g2: number, b2: number): number {
	return (r1 - r2) ** 2 + (g1 - g2) ** 2 + (b1 - b2) ** 2;
}

export function rgbTo256(r: number, g: number, b: number): number {
	const rIdx = findClosestCubeIndex(r);
	const gIdx = findClosestCubeIndex(g);
	const bIdx = findClosestCubeIndex(b);
	const cubeR = CUBE_VALUES[rIdx];
	const cubeG = CUBE_VALUES[gIdx];
	const cubeB = CUBE_VALUES[bIdx];

	const cubeDist = colorDistance(r, g, b, cubeR, cubeG, cubeB);

	const isGrayish = Math.abs(r - g) < 20 && Math.abs(g - b) < 20 && Math.abs(r - b) < 20;
	if (isGrayish) {
		const avg = (r + g + b) / 3;
		const grayIdx = findClosestGrayIndex(avg);
		const grayVal = GRAY_VALUES[grayIdx];
		const grayDist = colorDistance(r, g, b, grayVal, grayVal, grayVal);

		if (grayDist < cubeDist) {
			return 232 + grayIdx;
		}
	}

	return 16 + 36 * rIdx + 6 * gIdx + bIdx;
}

export function hexTo256(hex: string): number {
	const { r, g, b } = hexToRgb(hex);
	return rgbTo256(r, g, b);
}

export function fgAnsi(color: string | number, mode: ColorMode): string {
	if (typeof color === "number") {
		return `\x1b[38;5;${color}m`;
	}
	if (!color.startsWith("#")) {
		return `\x1b[38;5;${color}m`;
	}

	if (mode === "256color") {
		return `\x1b[38;5;${hexTo256(color)}m`;
	}
	const { r, g, b } = hexToRgb(color);
	return `\x1b[38;2;${r};${g};${b}m`;
}

export function bgAnsi(color: string | number, mode: ColorMode): string {
	if (typeof color === "number") {
		return `\x1b[48;5;${color}m`;
	}
	if (!color.startsWith("#")) {
		return `\x1b[48;5;${color}m`;
	}

	if (mode === "256color") {
		return `\x1b[48;5;${hexTo256(color)}m`;
	}
	const { r, g, b } = hexToRgb(color);
	return `\x1b[48;2;${r};${g};${b}m`;
}

export function resolveVarRefs(
	val: ColorValue,
	vars: Record<string, ColorValue>,
	mode: ColorMode,
	seen: Set<string> = new Set(),
): string | number {
	if (Array.isArray(val)) {
		return mode === "truecolor"
			? resolveVarRefs(val[0], vars, mode, seen)
			: resolveVarRefs(val[1] ?? val[0], vars, mode, seen);
	}

	if (typeof val === "string") {
		const varName = val.startsWith("$") ? val.slice(1) : val;
		if (vars && varName in vars) {
			if (seen.has(varName)) {
				throw new Error(`Circular variable reference: ${val}`);
			}
			seen.add(varName);

			const resolved = vars[varName];
			if (!resolved) {
				throw new Error(`Undefined variable: ${val}`);
			}
			return resolveVarRefs(resolved, vars, mode, seen);
		}
	}

	return val;
}

export function resolveThemeColors<T extends Record<string, ColorValue>>(
	colors: T,
	vars: Record<string, ColorValue> = {},
	mode: ColorMode,
): Record<keyof T, string | number> {
	const result = {} as Record<keyof T, string | number>;
	for (const [k, v] of Object.entries(colors)) {
		result[k as keyof T] = resolveVarRefs(v, vars, mode);
	}
	return result;
}
