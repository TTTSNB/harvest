//! A household as the plain input of the ledger, with what he would answer. Every value is invented.
#![allow(dead_code)] // each test binary uses its own part
use harvest_core::{
    file::{days::PaperDays, ledger::Input, links},
    model::{ids::*, Always, AlwaysRule, AlwaysUse, OnCharge, Owned, Owner, Row, UsedFor, Whose},
    money::Money,
    read::{Date, Kind},
};
use harvest_synth::household::*;
use std::sync::Arc;

const ROOT: &str = "https://github.com/TTTSNB/harvest/id/";

pub fn account(n: usize) -> AccountId {
    AccountId::parse(&format!("{ROOT}a/{n:032x}")).expect("an id")
}
pub fn charge_id(n: u64) -> TransactionId {
    TransactionId::parse(&format!("{ROOT}t/{n:032x}")).expect("an id")
}
pub fn answer_id(n: u32) -> AnswerId {
    AnswerId::parse(&format!("{ROOT}x/{n:032x}")).expect("an id")
}
pub fn category() -> CategoryId {
    CategoryId::parse(&format!("{ROOT}c/{:032x}", 1)).expect("an id")
}
pub fn date((year, month, day): Day) -> Date {
    Date { year, month, day }
}

/// A plain row as a paper prints it.
pub fn row(id: TransactionId, on: usize, day: Day, cents: i64, kind: Kind, text: &str) -> Row {
    Row {
        id,
        date: date(day),
        amount: Money::from_cents(cents),
        account: account(on),
        kind,
        description: vec![text.to_owned()],
        filing: None,
        held: None,
        texts: vec![text.to_owned()],
        card: None,
        through: None,
        fee: None,
        reference: None,
        layout: "bank-list".to_owned(),
        printed: Money::from_cents(cents),
        made: None,
        posted: Some(date(day)),
        sent_back: false,
        filed_by: None,
        offered: None,
        payee: None,
        to: vec![],
    }
}

pub fn owned(number: u32, on: usize, whose: Whose, card: Option<&str>, since: Option<Day>) -> Owned {
    let owner = Owner { whose, card: card.map(str::to_owned), since: since.map(date) };
    Owned { id: answer_id(number), number, account: account(on), owner }
}

pub fn kind_of(kind: Type) -> Kind {
    match kind {
        Type::Paid => Kind::Paid,
        Type::Received => Kind::Received,
        Type::Purchase => Kind::Purchase,
        Type::Payment => Kind::Payment,
        Type::Credit => Kind::Credit,
        Type::Transfer => Kind::Transfer,
        Type::PaymentOrCredit => Kind::PaymentOrCredit,
    }
}

/// The id of row `n` when the papers come in the order `salt` stands for: an odd factor makes
/// every order distinct ids.
pub fn id_of(n: usize, salt: u64) -> TransactionId {
    charge_id((n as u64 + 1).wrapping_mul(2 * salt + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

/// The rows and papers, every account answered for.
pub fn input(h: &Household, salt: u64) -> Input {
    let mut out = Input::default();
    for (n, r) in h.rows.iter().enumerate() {
        let mut x = row(id_of(n, salt), r.account, r.day, r.cents, kind_of(r.kind), &r.text);
        x.card = r.card.map(str::to_owned);
        x.through = r.through.clone();
        x.fee = r.fee.map(Money::from_cents);
        x.reference = r.reference.clone();
        x.layout = match r.account {
            PAY_LIST => "pay-list",
            APP => "app-list",
            CARD_A | CARD_B => "two-date-card",
            _ => "bank-list",
        }
        .to_owned();
        out.rows.insert(x.id.clone(), Arc::new(x));
    }
    out.papers = h
        .papers
        .iter()
        .map(|p| PaperDays {
            account: account(p.account),
            export: p.export,
            opening: p.opening.map(date),
            first: date(p.first),
            last: date(p.last),
            balances: p.balances.map(|b| b.map(Money::from_cents)),
        })
        .collect();
    for (n, ending) in ENDINGS.iter().enumerate() {
        if let Some(e) = ending {
            out.endings.push(((*e).to_owned(), account(n)));
            out.own_endings.push((account(n), (*e).to_owned()));
        }
    }
    out.endings.push((SECOND_CARD.to_owned(), account(CARD_A)));
    let both = || Whose::Own(UsedFor::Both);
    out.answers.owned = (0..=LOAN).map(|n| owned(n as u32 + 1, n, both(), None, None)).collect();
    out.answers.owned.push(owned(50, CARD_A, both(), Some(SECOND_CARD), None));
    out
}

/// What he says of the routes and of which account paid. The rules point to charges of their own,
/// so that they hold whichever paper is left out.
pub fn routes_and_sources(input: &mut Input) {
    let since = date((2024, 1, 1));
    for (n, text, to) in [(1u64, CARD_TEXT, vec![CARD_A, CARD_B]), (2, APP_TEXT, vec![APP])] {
        let on = charge_id(n);
        input.gone.push(OnCharge { id: on.clone(), texts: vec![text.to_owned()], card: None, printed: Money::from_cents(100) });
        let used = AlwaysUse::Transfer(to.into_iter().map(account).collect());
        let number = 100 + n as u32;
        input.answers.rules.push(AlwaysRule { id: answer_id(number), number, on, always: Always { used, since } });
    }
    for (number, about, through) in [(201, APP, Some(DEBIT_WORD)), (202, PAY_LIST, None)] {
        input.answers.paid_from.push(links::PaidFrom {
            number,
            about: Ok(account(about)),
            through: through.map(str::to_owned),
            to: vec![account(CHECKING)],
            not_from: vec![],
        });
    }
}
