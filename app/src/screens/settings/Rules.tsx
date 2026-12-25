// "Automatic filing rules" (W3 section 8.2): shop, filed under, from when, how many payments in the
// year at the top and their amount; Remove. Before he clicks he reads what the rule files, in every
// year, and what stops when it goes. Another year he has begun is asked about, as for any answer.
// `Would.replaces` and `Shown.notes` are not this screen's.
import { useRef } from 'react';
import { useBook, useBooks } from '../../books';
import { Outcome, StoreButton, useClick, useForm, useStored } from '../../Click';
import { isoDate, money, shownAmount } from '../../format';
import * as ipc from '../../ipc';
import type { Change, RuleView, Said, YearView } from '../../ipc';
import { categoryName, accountName } from '../review/order';
import { SINGLE } from '../review/singleWords';
import { TEXT } from '../../messages';
import { Block, Ready, useLedger } from './Block';
import { SET } from './words';

/** What a rule files things as, in his words. */
export function filingOf(rule: Pick<RuleView, 'used' | 'category'> & { to?: string[] }, year: YearView): string {
  switch (rule.used) {
    case 'business':
      return categoryName(year, rule.category ?? undefined) || SET.aShop;
    case 'personal':
      return TEXT.review.personal;
    case 'set_aside':
      return TEXT.review.notAgain;
    case 'transfer':
      return SET.paymentTo((rule.to ?? []).map((id) => accountName(year, id)));
    default:
      return SINGLE.askEachTime;
  }
}

/** Where the payments of the year at the top went, from the places the core says grew. */
function wentWhere(changed: Change[], year: number): string[] {
  const grew = new Map<string, { kind: string; name?: string; n: number }>();
  for (const c of changed.filter((c) => c.year === year)) {
    const n = c.after.count - c.before.count;
    if (n <= 0) continue;
    const key = `${c.place.kind} ${c.place.id ?? ''}`;
    grew.set(key, { kind: c.place.kind, name: c.place.name, n: n + (grew.get(key)?.n ?? 0) });
  }
  return [...grew.values()].map((g) => SET.wentTo(g.kind, g.name, g.n));
}

function Rule({ rule, year, at, focus }: { rule: RuleView; year: YearView; at: number; focus: () => void }) {
  const { busy, send } = useClick();
  const stored = useStored();
  const form = `rule:${rule.answer}`;
  const { asking } = useForm(form);
  const shop = rule.text ?? SET.aShop;
  const filing = filingOf(rule, year);
  const here = rule.filed.find((y) => y.year === at);
  const years = [...rule.filed].sort((a, b) => b.year - a.year).map((y) => ({ year: y.year, count: y.count, amount: shownAmount(y.amount).text }));

  const remove = () =>
    void send({
      form,
      what: SET.removeWhat(shop, filing),
      holds: (said: Said[]) => !said.some((s) => s.answer === rule.answer),
      effect: false,
      line: (changed) => SET.removed(shop, filing, at, here?.count ?? null, wentWhere(changed, at)),
      then: focus,
      send: (on) => ipc.takeBack([rule.answer], on),
    });

  return (
    <tbody>
      <tr>
        <th scope="row">{shop}</th>
        <td>{filing}</td>
        <td>{SET.from(isoDate(rule.since))}</td>
        <td className="number">{here ? here.count.toLocaleString('en-US') : SET.none}</td>
        <td className="number">{here ? shownAmount(here.amount).text : ''}</td>
        <td>
          {!asking && (
            <StoreButton of={`${rule.answer}:${stored}`} className="button small" disabled={busy} aria-label={SET.removeOf(shop, isoDate(rule.since))} onClick={remove}>
              {SET.remove}
            </StoreButton>
          )}
        </td>
      </tr>
      <tr className="rule-more">
        <td colSpan={6}>
          <p className="note">{SET.ruleReach(years, rule.then ? { since: isoDate(rule.then.since), as: filingOf(rule.then, year), asks: rule.then.used === 'review', upTo: rule.then.up_to && money(rule.then.up_to) } : null, rule.otherwise)}</p>
          {rule.up_to && <p className="note">{SET.upTo(money(rule.up_to))}</p>}
          {rule.otherwise > 0 && <p className="note">{years.length ? SET.otherwise(rule.otherwise) : SET.withAnswer(rule.otherwise)}</p>}
          <Outcome form={form} />
        </td>
      </tr>
    </tbody>
  );
}

export function Rules() {
  const rules = useBook('rules');
  const year = useLedger();
  const { year: at } = useBooks();
  const head = useRef<HTMLHeadingElement>(null);
  const C = SET.ruleColumns;
  return (
    <Block title={SET.rules} note={rules.data ? SET.rulesNote(rules.data.length) : ''} head={head}>
      <Ready of={[rules, year]}>
        {() =>
          rules.data!.length ? (
            <table className="rules">
              <caption className="away">{SET.rules}</caption>
              <thead>
                <tr>
                  <th scope="col">{C.shop}</th>
                  <th scope="col">{C.filed}</th>
                  <th scope="col">{C.from}</th>
                  <th scope="col" className="number">
                    {C.count(at)}
                  </th>
                  <th scope="col" className="number">
                    {C.amount}
                  </th>
                  <th scope="col">
                    <span className="away">{C.action}</span>
                  </th>
                </tr>
              </thead>
              {rules.data!.map((rule) => (
                <Rule key={rule.answer} rule={rule} year={year.data!} at={at} focus={() => head.current?.focus()} />
              ))}
            </table>
          ) : (
            <p>{SET.noRules}</p>
          )
        }
      </Ready>
    </Block>
  );
}
