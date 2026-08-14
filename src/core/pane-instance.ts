import { EventEmitter } from 'events';
import { PaneId, PaneType } from './pane-types.js';

export class Pane extends EventEmitter {
    public id: PaneId;
    public type: PaneType;
    public lastCommand: string = '';
    public buffer: string[] = [];

    constructor(id: PaneId, type: PaneType = PaneType.Terminal) {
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

    setBuffer(entries: string[]) {
        this.buffer = entries.slice(-1000);
    }
}
