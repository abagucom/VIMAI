import { resolve } from 'node:path';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  resolve: {
    alias: [
      { find: '@earendil-works/vimai-agent-core/node', replacement: resolve(__dirname, 'packages/agent/src/proxy/node.ts') },
      { find: '@earendil-works/vimai-agent-core', replacement: resolve(__dirname, 'packages/agent/src/index.ts') },
      { find: '@earendil-works/vimai-ai/oauth', replacement: resolve(__dirname, 'packages/ai/src/oauth.ts') },
      { find: '@earendil-works/vimai-ai', replacement: resolve(__dirname, 'packages/ai/src/index.ts') },
      { find: '@earendil-works/vimai-tui', replacement: resolve(__dirname, 'packages/tui/src/index.ts') },
    ],
  },
  test: {
    exclude: [
      '**/node_modules/**',
      '**/dist/**',
      '**/.vimai/**',
      '**/target/**',
      '**/build/**'
    ],
    environment: 'node',
    env: {
      VIMAI_USE_FULL_MODEL_CATALOG: '1',
      OPENAI_API_KEY: '',
    },
  },
});
