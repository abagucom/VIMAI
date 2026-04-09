import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    exclude: [
      '**/node_modules/**',
      '**/dist/**',
      '**/.vimai/**',
      '**/target/**',
      '**/build/**'
    ],
    environment: 'node',
  },
});
