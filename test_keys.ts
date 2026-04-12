import { InputDispatcher } from './src/app/input-dispatch.js';

console.log(InputDispatcher.matchesShortcutBindings({ full: 'k', name: 'k' } as any, ['k', 'up']));
console.log(InputDispatcher.matchesShortcutBindings({ full: 'up', name: 'up' } as any, ['k', 'up']));
