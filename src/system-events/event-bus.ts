export class EventBus {
	private listeners = new Map<string, Array<(...args: any[]) => void>>();

	on(event: string, fn: (...args: any[]) => void): void {
		const list = this.listeners.get(event) ?? [];
		list.push(fn);
		this.listeners.set(event, list);
	}

	off(event: string, fn: (...args: any[]) => void): void {
		const list = this.listeners.get(event) ?? [];
		this.listeners.set(event, list.filter((l) => l !== fn));
	}

	emit(event: string, ...args: any[]): void {
		const list = this.listeners.get(event) ?? [];
		for (const fn of list) {
			fn(...args);
		}
	}
}

export function createEventBus(): EventBus {
	return new EventBus();
}
