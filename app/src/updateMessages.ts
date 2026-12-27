// The wording of updates. Written for Windows; `say` turns it into the Mac's.
import { TEXT } from './messages';
import type { UpdateCode } from './updateIpc';

export const UPDATE_CODES: Record<UpdateCode, string> = {
  offline: 'HARVEST could not reach GitHub, where its updates are kept. Check the internet connection and try again.',
  not_genuine: 'This update does not carry the right signature, so HARVEST did not install it. Nothing was changed, and your records are safe. Please tell the person who looks after HARVEST.',
  by_hand: 'This update has to be installed by hand. Please ask the person who looks after HARVEST.',
  gave_up: 'HARVEST {version} could not be installed, twice. HARVEST will wait for the next version. You can go on working; your records are safe. Please tell the person who looks after HARVEST.',
  disk_full: 'There is not enough free space for the update. Free 1 GB, then try again.',
  no_way_back: 'HARVEST could not fetch the installer of the version you have now, which it keeps in case the new one does not work. Nothing was changed. Try again tomorrow. If it says this again, tell the person who looks after HARVEST.',
  still_busy: 'HARVEST is still reading a file. Try again in a few minutes. If it says this again, close HARVEST and open it again; it will then skip that file, and you can update.',
  backup_needed: 'HARVEST could not make a backup just now. Your records have not been changed. You can try again, or update now with a copy of your records kept on this PC.',
  installer_blocked: 'Windows or your virus scanner did not let the installer start. HARVEST was not changed, and your records are as they were. Try again; if it happens twice, tell the person who looks after HARVEST.',
  not_installed: 'The update was not installed. You still have HARVEST {version}, and your records are as they were. You can try again in Settings.',
  went_back: 'You are back on HARVEST {version}. Your records are as they were. HARVEST will not offer the version you left again; it will offer the next one when there is one.',
  back_missing: 'The installer of the version before is missing. Please call the person who looks after HARVEST. You can go on using HARVEST {version} meanwhile.',
  could_not_prepare: 'HARVEST could not get the update ready. Nothing was changed, and your records are as they were. Try again; if it says this again, tell the person who looks after HARVEST.',
  copy_failed: 'HARVEST could not make a copy of your records, so it did not update. Your records have not been changed. Please tell the person who looks after HARVEST.',
};

/** `backup_needed`, where the reason asks for other words. */
export const NO_BACKUP: Partial<Record<string, string>> = {
  backup_none: 'You have not chosen a place for backups yet. You can choose one in Settings first, or update now with a copy of your records, made on this PC in the folder HARVEST Updates.',
  backup_place_missing: 'Your backup folder cannot be reached. Check that Google Drive is running, or that the drive is connected, and try again, or update now with a copy of your records kept on this PC.',
};

export const UPDATE_TEXT = {
  title: 'Updates',
  running: (v: string) => `You have HARVEST ${v}.`,
  checked: (when: string) => `Last checked ${when}.`,
  never: 'Not checked yet.',
  checkNow: 'Check now',
  checking: 'Looking for a new version.',
  offer: (version: string, date: string) => `HARVEST ${version}, ${date}`,
  size: (megabytes: number) => `${megabytes} MB to download.`,
  now: 'Update now',
  what: 'HARVEST first saves your records, then installs the new version and opens again. Your records are not changed. This takes a few minutes; do not open HARVEST yourself while it does. You can wait as long as you like.',
  copyOnly: 'Use a copy on this PC instead',
  downloading: (percent: number) => `Downloading: ${percent}%`,
  saving: 'Saving your records first.',
  installing: 'Installing. HARVEST will close and open again by itself. Please wait; do not open it yourself.',
  goingBack: (v: string) => `Going back to HARVEST ${v}. HARVEST will close and open again by itself. Your records stay as they are.`,
  installingTitle: 'Updating HARVEST',
  goingBackTitle: 'Going back',
  // What he types on a screen is kept (W3 section 9), except the words of recovery, which are
  // written nowhere.
  unfinished: (screen: string) =>
    `You have not finished ${screen}. Finish it first, or update now: ${screen === TEXT.recover.title ? 'you can type it again after the update' : 'what you typed will still be there'}.`,
  anyway: 'Update now',
  cancel: 'Finish it first',
  isNew: (running: string, back: string) => `HARVEST ${running} is new on this PC. If something looks wrong, you can go back to HARVEST ${back}. Your records stay as they are.`,
  tryFirst: 'Try this first.',
  sure: (back: string) => `Go back to HARVEST ${back}? Your records stay as they are.`,
  yesBack: (back: string) => `Yes, go back to HARVEST ${back}`,
  stay: (running: string) => `No, stay on HARVEST ${running}`,
  github: 'HARVEST asks GitHub when it starts, and once a day, whether there is a new version. GitHub sees your internet address, as with any website. Nothing about you or your records is sent.',
  needsHelper: 'An update needs the person who looks after HARVEST. See what it says.',
  notDone: 'HARVEST was not updated. See why.',
  updated: (v: string) => `HARVEST was updated to ${v}.`,
  ok: 'OK',
  goBack: (v: string) => `Go back to HARVEST ${v}`,
  ready: (v: string) => `HARVEST ${v} is ready. See what changed.`,
  barNone: 'Updates: none waiting',
  barReady: 'Update ready',
  barBusy: 'Update: in progress',
  barHelper: 'Update: ask your helper',
  barLate: (date: string) => `Updates: last checked ${date}`,
  barNever: 'Updates: never checked',
  barOff: 'Updates: off',
};
