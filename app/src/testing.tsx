// Shared by the tests: a stand-in backend and a fixed date.
import { mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/react';
import { StrictMode } from 'react';
import App from './App';
import { Clock } from './clock';
import intake from './contract/intake.json';
import states from './contract/states.json';
import updates from './contract/updates.json';
import type { AppState, Status } from './ipc';

export const STATES = states as AppState[];
export const WORDS = ['abandon', 'amount', 'liar', 'amount', 'expire', 'adjust', 'cage', 'coach'];

export function state(screen: AppState['screen'], more: Partial<AppState> = {}): AppState {
  return { screen, notices: [], version: '0.0.0', system: 'windows', ...more };
}

// The first answer of the contract, as an app whose updates are off gives it.
export const UPDATES_OFF = { ...updates[0], state: 'off' };

type Args = Record<string, unknown>;
export type Call = [command: string, args: Args];

export function backend(handlers: Record<string, (args: Args) => unknown>): Call[] {
  const calls: Call[] = [];
  mockIPC((command, args) => {
    const answer = handlers[command];
    // Every page asks these two; a test that says nothing of them does not see them.
    if (!answer && (command === 'update_state' || command === 'app_drawn')) return UPDATES_OFF;
    // Settings asks what a start over would clear; most tests have records with nothing answered, and a place chosen.
    if (!answer && command === 'again_look') return { sorted: 0, rules: 0, categories: 0, accounts: 0, other: 0, files: 0, taken_out: 0, missing: 0, exported: [], earlier: [] };
    if (!answer && command === 'again_waiting') return false;
    // The first steps are finished unless a test says it is in step 3.
    if (!answer && command === 'first_view') return { step: 0 };
    // The app is asked at every start whether an export is going on; most tests have none.
    if (!answer && command === 'export_status') return { done: 0, of: 0, step: 'idle' };
    calls.push([command, (args ?? {}) as Args]);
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

export const STATUS = intake as Status[];
// A place is chosen and nothing is wrong: with none chosen there is something to tell him.
export const quiet = (more: Partial<Status> = {}): Status => ({ ...STATUS[0], backup: { ...STATUS[0].backup, label: 'Backups › Stick' }, ...more });

type Handlers = Record<string, (args: Args) => unknown>;
/** The answers of open records with nothing in them. */
export const opened = (more: Handlers = {}): Handlers => ({
  app_state: () => state('open'),
  intake_status: () => quiet(),
  documents: () => [],
  questions: () => [],
  only_here: () => null,
  past: () => ({ reading: 0, books: [], headings: [], again: [] }),
  ...more,
});
