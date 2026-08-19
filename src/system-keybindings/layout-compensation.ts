import { clampRatio, LayoutNode, SplitDirection } from "../system-layout/layout-types.js";

export function layoutContainsPane(node: LayoutNode, paneId: number): boolean {
	if (node.type === "TabGroup") {
		return node.panes.includes(paneId);
	}
	return layoutContainsPane(node.first, paneId) || layoutContainsPane(node.second, paneId);
}

export function compensateLeftSideFixed(node: LayoutNode, paneId: number, growthFactor: number): LayoutNode {
	if (Math.abs(growthFactor - 1.0) < 1e-6 || node.type === "TabGroup") {
		return node;
	}

	if (node.direction === SplitDirection.Vertical) {
		if (layoutContainsPane(node.second, paneId)) {
			const nextRatio = clampRatio(node.ratio / growthFactor);
			const secondGrowth = (growthFactor * (1.0 - nextRatio)) / (1.0 - node.ratio);
			return {
				...node,
				ratio: nextRatio,
				second: compensateLeftSideFixed(node.second, paneId, secondGrowth),
			};
		}

		if (layoutContainsPane(node.first, paneId)) {
			return {
				...node,
				first: compensateLeftSideFixed(node.first, paneId, growthFactor),
			};
		}

		return node;
	}

	return {
		...node,
		first: compensateLeftSideFixed(node.first, paneId, growthFactor),
		second: compensateLeftSideFixed(node.second, paneId, growthFactor),
	};
}

export function compensateTopSideFixed(node: LayoutNode, paneId: number, growthFactor: number): LayoutNode {
	if (Math.abs(growthFactor - 1.0) < 1e-6 || node.type === "TabGroup") {
		return node;
	}

	if (node.direction === SplitDirection.Horizontal) {
		if (layoutContainsPane(node.second, paneId)) {
			const nextRatio = clampRatio(node.ratio / growthFactor);
			const secondGrowth = (growthFactor * (1.0 - nextRatio)) / (1.0 - node.ratio);
			return {
				...node,
				ratio: nextRatio,
				second: compensateTopSideFixed(node.second, paneId, secondGrowth),
			};
		}

		if (layoutContainsPane(node.first, paneId)) {
			return {
				...node,
				first: compensateTopSideFixed(node.first, paneId, growthFactor),
			};
		}

		return node;
	}

	return {
		...node,
		first: compensateTopSideFixed(node.first, paneId, growthFactor),
		second: compensateTopSideFixed(node.second, paneId, growthFactor),
	};
}

export function resizeFocusedWidthInLayout(node: LayoutNode, paneId: number, step: number): LayoutNode | null {
	if (node.type === "TabGroup") return null;

	const firstContains = layoutContainsPane(node.first, paneId);
	const secondContains = layoutContainsPane(node.second, paneId);

	if (firstContains) {
		const resizedChild = resizeFocusedWidthInLayout(node.first, paneId, step);
		if (resizedChild) return { ...node, first: resizedChild };
		if (node.direction === SplitDirection.Vertical) {
			const nextRatio = clampRatio(node.ratio + step);
			if (nextRatio !== node.ratio) {
				const growthFactor = nextRatio / node.ratio;
				return {
					...node,
					ratio: nextRatio,
					first: compensateLeftSideFixed(node.first, paneId, growthFactor),
				};
			}
		}
	} else if (secondContains) {
		const resizedChild = resizeFocusedWidthInLayout(node.second, paneId, step);
		if (resizedChild) return { ...node, second: resizedChild };
		if (node.direction === SplitDirection.Vertical) {
			const nextRatio = clampRatio(node.ratio - step);
			if (nextRatio !== node.ratio) {
				const oldSecondRatio = 1.0 - node.ratio;
				const nextSecondRatio = 1.0 - nextRatio;
				const growthFactor = nextSecondRatio / oldSecondRatio;
				return {
					...node,
					ratio: nextRatio,
					second: compensateLeftSideFixed(node.second, paneId, growthFactor),
				};
			}
		}
	}

	return null;
}

export function resizeFocusedHeightInLayout(node: LayoutNode, paneId: number, step: number): LayoutNode | null {
	if (node.type === "TabGroup") return null;

	const firstContains = layoutContainsPane(node.first, paneId);
	const secondContains = layoutContainsPane(node.second, paneId);

	if (firstContains) {
		const resizedChild = resizeFocusedHeightInLayout(node.first, paneId, step);
		if (resizedChild) return { ...node, first: resizedChild };
		if (node.direction === SplitDirection.Horizontal) {
			const nextRatio = clampRatio(node.ratio + step);
			if (nextRatio !== node.ratio) {
				const growthFactor = nextRatio / node.ratio;
				return {
					...node,
					ratio: nextRatio,
					first: compensateTopSideFixed(node.first, paneId, growthFactor),
				};
			}
		}
	} else if (secondContains) {
		const resizedChild = resizeFocusedHeightInLayout(node.second, paneId, step);
		if (resizedChild) return { ...node, second: resizedChild };
		if (node.direction === SplitDirection.Horizontal) {
			const nextRatio = clampRatio(node.ratio - step);
			if (nextRatio !== node.ratio) {
				const oldSecondRatio = 1.0 - node.ratio;
				const nextSecondRatio = 1.0 - nextRatio;
				const growthFactor = nextSecondRatio / oldSecondRatio;
				return {
					...node,
					ratio: nextRatio,
					second: compensateTopSideFixed(node.second, paneId, growthFactor),
				};
			}
		}
	}

	return null;
}
