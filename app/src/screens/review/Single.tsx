// The other single questions (W3 section 4.2): two rules that differ, papers waited for, and the
// two that only lead to another screen. A payment to file by hand is in `One.tsx`.
import { useBook, useBooks } from '../../books';
import { Outcome, StoreButton } from '../../Click';
import { isoDate, periodText } from '../../format';
import * as ipc from '../../ipc';
import type { RuleView } from '../../ipc';
import { TEXT, codeText } from '../../messages';
import { FileOne } from './One';
import { accountName, filingName } from './order';
import { DecideLater, PaneHead, Payments } from './Pane';
import { SINGLE } from './singleWords';
import { useAnswer, type Props } from './useAnswer';
import { WORDS } from './words';

const T = TEXT.review;
const title = (code: string) => <p className="asks">{WORDS.titles[code]}</p>;

export function Single(props: Props) {
  switch (props.row.code) {
    case 'payee':
    case 'no_name':
    case 'no_paper':
      return <FileOne {...props} mode={props.row.code} />;
    case 'rules_differ':
      return <RulesDiffer {...props} />;
    case 'waiting_paper':
      return <WaitingPaper {...props} />;
    case 'file_question':
      return <FileQuestion {...props} />;
    default:
      return <WaitingAnswer {...props} />;
  }
}

/** "Always Supplies, from Jan 1, 2025": a rule as he reads it. */
function ruleWords(rule: RuleView | undefined, year: Parameters<typeof filingName>[0]): string {
  if (!rule) return SINGLE.ruleUnknown;
  const filing = rule.used === 'transfer' ? T.moved : rule.used === 'review' ? SINGLE.askEachTime : filingName(year, rule.used, rule.category ?? undefined);
  return T.ruleFrom(filing, isoDate(rule.since));
}

/** Two rules fit this shop: he keeps one, and the other is taken back. */
function RulesDiffer(props: Props) {
  const { row, tools } = props;
  const { year } = tools;
  const item = row.items![0];
  const { form, busy, send, asking, common } = useAnswer(props, false);
  const rules = useBook('rules').data ?? [];
  const found = (item.rules ?? []).map((id) => rules.find((r) => r.answer === id));

  function keep(at: number) {
    const [mine, other] = [found[at], item.rules![1 - at]];
    const words = ruleWords(mine, year);
    void send({
      ...common(),
      what: SINGLE.useRuleWhat(words),
      line: SINGLE.ruleUsed(words),
      send: (on) => ipc.takeBack([other], on),
    });
  }

  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        {title(row.code)}
        <p>{codeText('rules_differ', 'windows')}</p>
        {found.map((rule, at) => (
          <div key={item.rules![at]} role="group" aria-label={ruleWords(rule, year)} className="rule-choice">
            <p>{ruleWords(rule, year)}</p>
            <p className="note">{T.otherRuleGoes}</p>
            {!asking && (
              <StoreButton of={`rule ${at}`} className="button primary" disabled={busy || !rule} onClick={() => keep(at)}>
                {T.useThisOne}
              </StoreButton>
            )}
          </div>
        ))}
        <Payments charges={row.items![0].charges ?? []} year={year} open={tools.open} />
        <Outcome form={form} />
        <div className="buttons">
          <DecideLater tools={tools} />
        </div>
      </div>
    </>
  );
}

/** A payment went to an account whose statement HARVEST does not have yet. */
function WaitingPaper(props: Props) {
  const { row, tools, add } = props;
  const { year } = tools;
  const item = row.items![0];
  const charges = item.charges ?? [];
  const { form, busy, send, asking, common } = useAnswer(props, false);
  const account = accountName(year, item.account!);
  const days = charges.map((c) => c.date).sort();
  const [from, to] = [days[0], days[days.length - 1]];

  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        {title(row.code)}
        <p>{codeText('waiting_paper', 'windows', { account })}</p>
        <Payments charges={charges} year={year} open={tools.open} />
        <Outcome form={form} />
        {!asking && (
          <div className="buttons">
            <button type="button" className="button primary" onClick={add}>
              {TEXT.filing.answers.waiting_paper.add}
            </button>
            <StoreButton
              of="none"
              className="button"
              disabled={busy}
              onClick={() =>
                void send({
                  ...common(),
                  what: SINGLE.noStatementWhat(account),
                  line: SINGLE.noStatement(account, from === to ? isoDate(from) : periodText([from, to])),
                  send: (on) => ipc.noStatement(item.account!, from, to, on),
                })
              }
            >
              {TEXT.filing.answers.waiting_paper.none}
            </StoreButton>
            <DecideLater tools={tools} />
          </div>
        )}
      </div>
    </>
  );
}

/** A question about the file this payment is on: it is answered in Documents. */
function FileQuestion({ row, tools, go }: Props) {
  const item = row.items![0];
  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        {title(row.code)}
        <p>{codeText('file_question', 'windows')}</p>
        <Payments charges={item.charges ?? []} year={tools.year} open={tools.open} />
        <div className="buttons">
          <button type="button" className="button primary" onClick={() => go('documents', item.document)}>
            {T.openInDocuments}
          </button>
          <DecideLater tools={tools} />
        </div>
      </div>
    </>
  );
}

/** The question this payment waits for is asked in another year. */
function WaitingAnswer({ row, tools }: Props) {
  const item = row.items![0];
  const { choose } = useBooks();
  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        {title(row.code)}
        <p>{codeText('waiting_answer', 'windows', { year: item.year })}</p>
        <Payments charges={item.charges ?? []} year={tools.year} open={tools.open} />
        <div className="buttons">
          {item.year !== undefined && (
            <button type="button" className="button primary" onClick={() => choose(item.year!)}>
              {T.openYear(item.year)}
            </button>
          )}
          <DecideLater tools={tools} />
        </div>
      </div>
    </>
  );
}
