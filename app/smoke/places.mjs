// Where HARVEST makes its inbox on this PC: the rule of the app (`exporting::files::default_inbox`), so that
// a walk on a PC whose Documents lies in OneDrive looks where the app really puts it, his user folder.
import { join } from 'node:path';

const ROOTS = ['OneDrive', 'OneDriveConsumer', 'OneDriveCommercial'];

/** Whether `folder` lies in a folder that OneDrive's variables name, or in one called `OneDrive`. */
export function inOneDrive(folder, env = process.env) {
  // Whole folders, either slash, as Windows compares them: `OneDrive2` is not in `OneDrive`.
  const parts = (path) => path.split(/[\\/]+/).filter(Boolean).map((part) => part.toLowerCase());
  const below = (root) => {
    const [inside, of] = [parts(folder), parts(root)];
    return of.every((part, i) => inside[i] === part);
  };
  return ROOTS.some((name) => env[name] && below(env[name])) || folder.split(/[\\/]/).some((part) => part.toLowerCase() === 'onedrive');
}

/** The folder the inbox is made in: Documents, unless OneDrive copies it, and then his user folder. */
export function inboxFolder(powershell, env = process.env) {
  const documents = powershell("[Environment]::GetFolderPath('MyDocuments')");
  return join(inOneDrive(documents, env) ? env.USERPROFILE : documents, 'HARVEST Inbox');
}
