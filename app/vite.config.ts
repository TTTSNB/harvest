import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  // No asset becomes a data: address, which the content security policy refuses.
  build: { assetsInlineLimit: 0, outDir: 'dist' },
  test: { environment: 'jsdom', include: ['src/**/*.test.tsx'], setupFiles: ['src/setup-tests.ts'] },
});
