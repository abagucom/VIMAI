import { describe, expect, it } from 'vitest';
import { AuthStorage } from '../../../src/system-core/auth-storage.js';

describe('AuthStorage', () => {
    it('creates in memory instance', () => {
        const storage = AuthStorage.inMemory();
        expect(storage).toBeDefined();
    });
});
