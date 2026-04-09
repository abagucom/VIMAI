import { describe, it, expect } from 'vitest';

describe('AICoder Endpoint Parsing', () => {
    it('parses basic ollama URL', () => {
        const parseUrl = (url: string) => {
            if (!url) return { host: '127.0.0.1', port: 11434, path: '/api' };
            const u = new URL(url);
            return { host: u.hostname, port: parseInt(u.port) || (u.protocol === 'https:' ? 443 : 80), path: u.pathname };
        };

        const result = parseUrl('http://localhost:11434/api/generate');
        expect(result.host).toBe('localhost');
        expect(result.port).toBe(11434);
    });

    it('swaps generate for chat segment', () => {
        const swapPath = (path: string, from: string, to: string) => {
            if (path.endsWith(from)) {
                return path.substring(0, path.length - from.length) + to;
            }
            return path;
        };
        expect(swapPath('/api/generate', 'generate', 'chat')).toBe('/api/chat');
    });
});
