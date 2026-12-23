import '@testing-library/jest-dom/vitest';
import { clearMocks } from '@tauri-apps/api/mocks';
import { cleanup } from '@testing-library/react';
import { afterEach, vi } from 'vitest';

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  // The test of the built files runs without a page.
  if (typeof window === 'undefined') return;
  localStorage.clear();
  sessionStorage.clear();
  clearMocks();
});
