import { EventEmitter } from 'events';

export enum PaneType {
    Terminal = 'Terminal',
    Editor = 'Editor',
}

export class Pane extends EventEmitter {
    public id: string;
    public type: PaneType;
    public lastCommand: string = '';
    public buffer: string[] = [];

    constructor(id: string, type: PaneType = PaneType.Terminal) {
        super();
        this.id = id;
        this.type = type;
    }

    addData(data: string) {
        this.buffer.push(data);
        if (this.buffer.length > 1000) this.buffer.shift();
        this.emit('data', data);
    }

    clear() {
        this.buffer = [];
    }
}

export class PaneManager {
    private panes: Map<string, Pane> = new Map();
    private activePaneId: string = '';

    createPane(type: PaneType = PaneType.Terminal): Pane {
        const id = Math.random().toString(36).substring(7);
        const pane = new Pane(id, type);
        this.panes.set(id, pane);
        if (!this.activePaneId) this.activePaneId = id;
        return pane;
    }

    getActivePane(): Pane | undefined {
        return this.panes.get(this.activePaneId);
    }

    setActivePane(id: string) {
        if (this.panes.has(id)) {
            this.activePaneId = id;
        }
    }

    getAllPanes(): Pane[] {
        return Array.from(this.panes.values());
    }
}
