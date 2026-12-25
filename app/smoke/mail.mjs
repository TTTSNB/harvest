// The stand-in for a mail program (E16, report.mjs): Windows starts it with the `mailto:` link of the report, and it
// writes the link, as it got it, into a file of the folder it is given. Nothing else; no window, no mail.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [folder, link] = process.argv.slice(2);
mkdirSync(folder, { recursive: true });
writeFileSync(join(folder, `link-${Date.now()}.txt`), link ?? '', 'utf8');
