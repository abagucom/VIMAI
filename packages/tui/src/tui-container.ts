import type { Component } from "./tui-types.js";

export class Container implements Component {
	protected children: Component[] = [];

	addChild(component: Component): void {
		this.children.push(component);
	}

	removeChild(component: Component): void {
		const index = this.children.indexOf(component);
		if (index !== -1) {
			this.children.splice(index, 1);
		}
	}

	clear(): void {
		this.children = [];
	}

	render(width: number): string[] {
		const lines: string[] = [];
		for (const child of this.children) {
			lines.push(...child.render(width));
		}
		return lines;
	}

	handleInput(keyData: string): void {
		for (const child of this.children) {
			child.handleInput?.(keyData);
		}
	}

	invalidate(): void {
		for (const child of this.children) {
			child.invalidate();
		}
	}
}
