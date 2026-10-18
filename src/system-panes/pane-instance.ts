import { EventEmitter } from 'events';
import { PaneId, PaneType } from './pane-types.js';

export class Pane extends EventEmitter {
    public id: PaneId;
    public type: PaneType;
    public lastCommand: string = '';
    private _rawBuffer: string[] = [];
    private _head: number = 0;
    private static readonly MAX_BUFFER_SIZE = 1000;

    constructor(id: PaneId, type: PaneType = PaneType.Terminal) {
        super();
        this.id = id;
        this.type = type;
    }

    get buffer(): string[] {
        if (this._head === 0) {
            return this._rawBuffer;
        }
        return this._rawBuffer.slice(this._head);
    }

    set buffer(entries: string[]) {
        this._rawBuffer = entries.slice(-Pane.MAX_BUFFER_SIZE);
        this._head = 0;
    }

    addData(data: string) {
        this._rawBuffer.push(data);
        const count = this._rawBuffer.length - this._head;
        if (count > Pane.MAX_BUFFER_SIZE) {
            this._head++;
            if (this._head >= 500) {
                this._rawBuffer = this._rawBuffer.slice(this._head);
                this._head = 0;
            }
        }
        this.emit('data', data);
    }

    clear() {
        this._rawBuffer = [];
        this._head = 0;
    }

    setBuffer(entries: string[]) {
        this._rawBuffer = entries.slice(-Pane.MAX_BUFFER_SIZE);
        this._head = 0;
    }
}
