// Shared by the tests: a stand-in backend and a fixed date.
import { mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/react';
import { StrictMode } from 'react';
import App from './App';
import { Clock } from './clock';
import states from './contract/states.json';
import type { AppState } from './ipc';

export const STATES = states as AppState[];
export const WORDS = ['abandon', 'amount', 'liar', 'amount', 'expire', 'adjust', 'cage', 'coach'];

export function state(screen: AppState['screen'], more: Partial<AppState> = {}): AppState {
  return { screen, notices: [], version: '0.0.0', system: 'windows', updates: 'off', ...more };
}

type Args = Record<string, unknown>;
export type Call = [command: string, args: Args];

export function backend(handlers: Record<string, (args: Args) => unknown>): Call[] {
  const calls: Call[] = [];
  mockIPC((command, args) => {
    calls.push([command, (args ?? {}) as Args]);
    const answer = handlers[command];
    if (!answer) throw new Error(`unexpected command ${command}`);
    return answer((args ?? {}) as Args);
  });
  return calls;
}

export function start() {
  return render(
    <StrictMode>
      <Clock.Provider value={() => ({ year: 2031, month: 3, day: 9 })}>
        <App />
      </Clock.Provider>
    </StrictMode>,
  );
}
