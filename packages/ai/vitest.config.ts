import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    globals: true,
    environment: 'node',
    testTimeout: 30000, // 30 seconds for API calls
    env: {
      VIMAI_USE_FULL_MODEL_CATALOG: '1',
    },
  }
});