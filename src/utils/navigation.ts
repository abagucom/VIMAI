export interface NavigableList {
    selected: number;
    totalItems: number;
}

export function wrapIndex(currentIndex: number, step: number, totalCount: number): number {
    if (totalCount <= 0) {
        return 0;
    }

    const normalizedCurrent = Math.max(0, currentIndex);
    const normalizedStep = step % totalCount;
    return (normalizedCurrent + normalizedStep + totalCount) % totalCount;
}

export class CircularNavigation {
    static move(currentIndex: number, delta: number, totalCount: number): number {
        return wrapIndex(currentIndex, delta, totalCount);
    }

    static next(currentIndex: number, totalCount: number): number {
        return wrapIndex(currentIndex, 1, totalCount);
    }

    static previous(currentIndex: number, totalCount: number): number {
        return wrapIndex(currentIndex, -1, totalCount);
    }
}
