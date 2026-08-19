import { ChildProcessWithoutNullStreams, spawn } from 'child_process';
import { EventEmitter } from 'events';
import readline from 'readline';
import { pluginLog } from '../plugins-tool-read/plugins.js';

export type PluginEventMessage =
    | { kind: 'stdout'; value: string }
    | { kind: 'stderr'; value: string }
    | { kind: 'rpc'; value: Record<string, unknown> };

export interface PluginEvent {
    name: string;
    message: PluginEventMessage;
}

export interface RpcNotification {
    method: string;
    params?: unknown;
}

function parseCommand(command: string): string[] {
    const parts = command.match(/(?:[^\s"']+|"[^"]*"|'[^']*')+/g) ?? [];
    return parts.map(part => part.replace(/^['"]|['"]$/g, ''));
}

export class PluginManager extends EventEmitter {
    private plugins: Map<string, ChildProcessWithoutNullStreams> = new Map();
    private events: PluginEvent[] = [];

    injectEvent(name: string, message: PluginEventMessage): void {
        const event = { name, message };
        this.events.push(event);
        this.emit('event', event);
    }

    drainEvents(): PluginEvent[] {
        const pending = [...this.events];
        this.events = [];
        return pending;
    }

    startPlugin(name: string, command: string): void {
        const parts = parseCommand(command);
        if (parts.length === 0) {
            throw new Error('Empty command string');
        }

        const child = spawn(parts[0], parts.slice(1), { stdio: 'pipe' });
        this.attachStream(name, child.stdout, 'stdout');
        this.attachStream(name, child.stderr, 'stderr');
        this.plugins.set(name, child);
    }

    broadcastNotification(notification: RpcNotification): void {
        const payload = `${JSON.stringify(notification)}\n`;
        for (const child of this.plugins.values()) {
            child.stdin.write(payload);
        }
    }

    stopAll(): void {
        for (const child of this.plugins.values()) {
            child.kill();
        }
        this.plugins.clear();
    }

    pluginNames(): string[] {
        return Array.from(this.plugins.keys());
    }

    private attachStream(name: string, stream: NodeJS.ReadableStream, kind: 'stdout' | 'stderr'): void {
        const reader = readline.createInterface({ input: stream });
        reader.on('line', line => {
            if (kind === 'stdout') {
                const trimmed = line.trim();
                if (trimmed) {
                    try {
                        const parsed = JSON.parse(trimmed) as Record<string, unknown>;
                        this.injectEvent(name, { kind: 'rpc', value: parsed });
                        pluginLog(name, line);
                        return;
                    } catch {
                        // Fall through to plain stdout handling.
                    }
                }

                this.injectEvent(name, { kind: 'stdout', value: line });
                pluginLog(name, line);
                return;
            }

            this.injectEvent(name, { kind: 'stderr', value: line });
            pluginLog(name, `[stderr] ${line}`);
        });
    }
}