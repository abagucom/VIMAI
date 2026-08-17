import { describe, expect, it } from 'vitest';
import { ModelRegistry } from '../../../../src/core/ai/model-registry/core/model-registry.js';
import { AuthStorage } from '../../../../src/core/system/services/auth-storage/part1/auth-storage.js';

describe('ModelRegistry', () => {
    it('creates in memory instance', () => {
        const storage = AuthStorage.inMemory();
        const registry = ModelRegistry.inMemory(storage);
        expect(registry).toBeDefined();
    });
});
