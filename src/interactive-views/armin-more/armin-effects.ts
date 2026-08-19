import { DISPLAY_HEIGHT, Effect, WIDTH } from "../../modes/interactive-views/armin/armin-data.js";

export function createEmptyGrid(): string[][] {
	const grid: string[][] = [];
	for (let row = 0; row < DISPLAY_HEIGHT; row++) {
		grid.push(new Array(WIDTH).fill(" "));
	}
	return grid;
}

export function initEffectState(effect: Effect, finalGrid: string[][]): {
	grid: string[][];
	state: any;
} {
	const grid = createEmptyGrid();
	let state: any;

	switch (effect) {
		case "typewriter":
			state = { pos: 0 };
			break;
		case "scanline":
			state = { row: 0 };
			break;
		case "rain": {
			const drops: { y: number; settled: number }[] = Array.from({ length: WIDTH }, () => ({
				y: -Math.floor(Math.random() * DISPLAY_HEIGHT * 2),
				settled: 0,
			}));
			state = { drops };
			break;
		}
		case "fade": {
			const positions: [number, number][] = [];
			for (let row = 0; row < DISPLAY_HEIGHT; row++) {
				for (let x = 0; x < WIDTH; x++) {
					positions.push([row, x]);
				}
			}
			for (let i = positions.length - 1; i > 0; i--) {
				const j = Math.floor(Math.random() * (i + 1));
				[positions[i], positions[j]] = [positions[j], positions[i]];
			}
			state = { positions, idx: 0 };
			break;
		}
		case "crt":
			state = { expansion: 0 };
			break;
		case "glitch":
			state = { phase: 0, glitchFrames: 8 };
			break;
		case "dissolve": {
			const dissolveGrid = Array.from({ length: DISPLAY_HEIGHT }, () =>
				Array.from({ length: WIDTH }, () => {
					const chars = [" ", "░", "▒", "▓", "█", "▀", "▄"];
					return chars[Math.floor(Math.random() * chars.length)];
				}),
			);
			const dissolvePositions: [number, number][] = [];
			for (let row = 0; row < DISPLAY_HEIGHT; row++) {
				for (let x = 0; x < WIDTH; x++) {
					dissolvePositions.push([row, x]);
				}
			}
			for (let i = dissolvePositions.length - 1; i > 0; i--) {
				const j = Math.floor(Math.random() * (i + 1));
				[dissolvePositions[i], dissolvePositions[j]] = [dissolvePositions[j], dissolvePositions[i]];
			}
			return { grid: dissolveGrid, state: { positions: dissolvePositions, idx: 0 } };
		}
	}

	return { grid, state };
}

export function tickEffect(
	effect: Effect,
	state: any,
	currentGrid: string[][],
	finalGrid: string[][],
): { done: boolean; newGrid: string[][] } {
	let newGrid = currentGrid;
	let done = false;

	switch (effect) {
		case "typewriter": {
			const pixelsPerFrame = 3;
			for (let i = 0; i < pixelsPerFrame; i++) {
				const row = Math.floor(state.pos / WIDTH);
				const x = state.pos % WIDTH;
				if (row >= DISPLAY_HEIGHT) {
					done = true;
					break;
				}
				newGrid[row][x] = finalGrid[row][x];
				state.pos++;
			}
			break;
		}
		case "scanline": {
			if (state.row < DISPLAY_HEIGHT) {
				for (let x = 0; x < WIDTH; x++) {
					newGrid[state.row][x] = finalGrid[state.row][x];
				}
				state.row++;
			} else {
				done = true;
			}
			break;
		}
		case "rain": {
			let allSettled = true;
			newGrid = createEmptyGrid();
			for (let x = 0; x < WIDTH; x++) {
				const drop = state.drops[x];
				for (let row = DISPLAY_HEIGHT - 1; row >= DISPLAY_HEIGHT - drop.settled; row--) {
					if (row >= 0) newGrid[row][x] = finalGrid[row][x];
				}
				if (drop.settled >= DISPLAY_HEIGHT) continue;
				allSettled = false;
				let targetRow = -1;
				for (let row = DISPLAY_HEIGHT - 1 - drop.settled; row >= 0; row--) {
					if (finalGrid[row][x] !== " ") {
						targetRow = row;
						break;
					}
				}
				drop.y++;
				if (drop.y >= 0 && drop.y < DISPLAY_HEIGHT) {
					if (targetRow >= 0 && drop.y >= targetRow) {
						drop.settled = DISPLAY_HEIGHT - targetRow;
						drop.y = -Math.floor(Math.random() * 5) - 1;
					} else {
						newGrid[drop.y][x] = "▓";
					}
				}
			}
			done = allSettled;
			break;
		}
		case "fade":
		case "dissolve": {
			const pixelsPerFrame = effect === "fade" ? 15 : 20;
			for (let i = 0; i < pixelsPerFrame; i++) {
				if (state.idx >= state.positions.length) {
					done = true;
					break;
				}
				const [row, x] = state.positions[state.idx];
				newGrid[row][x] = finalGrid[row][x];
				state.idx++;
			}
			break;
		}
		case "crt": {
			const midRow = Math.floor(DISPLAY_HEIGHT / 2);
			newGrid = createEmptyGrid();
			const top = midRow - state.expansion;
			const bottom = midRow + state.expansion;
			for (let row = Math.max(0, top); row <= Math.min(DISPLAY_HEIGHT - 1, bottom); row++) {
				for (let x = 0; x < WIDTH; x++) {
					newGrid[row][x] = finalGrid[row][x];
				}
			}
			state.expansion++;
			done = state.expansion > DISPLAY_HEIGHT;
			break;
		}
		case "glitch": {
			if (state.phase < state.glitchFrames) {
				newGrid = finalGrid.map((row) => {
					const offset = Math.floor(Math.random() * 7) - 3;
					const glitchRow = [...row];
					if (Math.random() < 0.3) {
						const shifted = glitchRow.slice(offset).concat(glitchRow.slice(0, offset));
						return shifted.slice(0, WIDTH);
					}
					if (Math.random() < 0.2) {
						const swapRow = Math.floor(Math.random() * DISPLAY_HEIGHT);
						return [...finalGrid[swapRow]];
					}
					return glitchRow;
				});
				state.phase++;
			} else {
				newGrid = finalGrid.map((row) => [...row]);
				done = true;
			}
			break;
		}
	}

	return { done, newGrid };
}
