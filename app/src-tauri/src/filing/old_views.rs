//! TEMPORARY: the list of work as it was, to compare.
use super::*;

/// Whether he has said that these two are not one payment.
fn refused(ledger: &Ledger, a: &TransactionId, b: &TransactionId) -> bool {
    ledger.answers().not_same.iter().any(|[x, y]| (x, y) == (a, b) || (x, y) == (b, a))
}

/// The rows he may still take for this charge.
fn candidates(ledger: &Ledger, t: &TransactionId) -> Vec<TransactionId> {
    ledger.others(t).into_iter().filter(|o| !refused(ledger, t, o)).collect()
}

/// A row on an app's list: it says who was paid, and its year asks about a pair.
fn behind(row: &Row) -> bool {
    row.through.is_some() || row.layout == "pay-list"
}

/// The year in whose list a charge is asked. One that is not held is asked in its own; a held one
/// stands under the question whose answer settles it, which may be of the year before or after.
/// `lists`: the ledger's lists of the years around it.
fn asked_in(ledger: &Ledger, lists: &BTreeMap<i32, Todo>, row: &Row) -> i32 {
    let (year, t) = (row.date.year, &row.id);
    let places = ledger.why(t);
    if !places.iter().any(|p| matches!(p.0, Place::Held(_))) {
        return year;
    }
    let near = [year - 1, year + 1];
    let freed = |y: i32| lists.get(&y).is_some_and(|l| l.apps.iter().any(|a| a.frees.contains(t)));
    let routed = |y: i32| lists.get(&y).is_some_and(|l| l.routes.iter().any(|r| r.charges.contains(t)));
    // A route that another year's app question has taken its charge from asks nothing of this one.
    let paid_by_route = |y: i32| {
        let asks = |c: &&TransactionId| {
            ![y - 1, y, y + 1].iter().any(|a| lists.get(a).is_some_and(|l| l.apps.iter().any(|q| q.frees.contains(c))))
        };
        lists.get(&y).is_some_and(|l| {
            l.routes.iter().flat_map(|r| &r.charges).filter(asks).any(|c| candidates(ledger, c).contains(t))
        })
    };
    if freed(year) || lists.get(&year).is_some_and(|l| l.sources.iter().any(|s| s.charges.contains(t))) {
        return year;
    }
    if let Some(other) = near.into_iter().find(|y| freed(*y)) {
        return other;
    }
    if routed(year) || paid_by_route(year) {
        return year;
    }
    if let Some(other) = near.into_iter().find(|y| paid_by_route(*y)) {
        return other;
    }
    // A pair across the turn of the year is asked in the year of the app's row.
    if !behind(row) && places.iter().any(|p| p.0 == Place::Held(Why::WhichPayment)) {
        let found: Vec<&Row> = candidates(ledger, t).iter().filter_map(|o| ledger.row(o)).collect();
        if let Some(first) = found.first() {
            let apps_year = first.date.year;
            if apps_year != year && found.iter().all(|r| behind(r) && r.date.year == apps_year) {
                return apps_year;
            }
        }
    }
    year
}

/// The question a held charge asks; none where another screen asks it.
fn held_item(ledger: &Ledger, t: &TransactionId) -> Option<Item> {
    let (place, _, step) = ledger.why(t).into_iter().find(|p| matches!(p.0, Place::Held(_)))?;
    let Place::Held(why) = place else { return None };
    let code = match &why {
        // `may_repeat` among the questions about files: Documents asks it.
        Why::Model(Held::NotAnswered) => Code::FileQuestion,
        // Asked with the source of the app.
        Why::WhichSource => return None,
        Why::Model(_) => Code::Held,
        Why::WhichPayment => Code::WhichPayment,
        Why::FiledTwice => Code::FiledTwice,
        Why::FiledButMoved => Code::FiledButMoved,
        Why::PayOrMoved => Code::PayOrMoved,
        Why::NotMine => Code::NotMine,
        Why::NotShown(_) => Code::NotShown,
    };
    let mut others = ledger.others(t);
    if let Step::Pair(with) = step {
        if !others.contains(&with) {
            others.push(with);
        }
    }
    let mut parts = Vec::new();
    let account = match why {
        Why::NotShown(a) => {
            let (equal, mut smaller) = ledger.not_shown_rows(t);
            others.extend(equal);
            smaller.retain(|o| !refused(ledger, t, o));
            parts = shown_of(ledger, &smaller);
            Some(a.as_str().to_owned())
        }
        _ => None,
    };
    // A row he has refused is not offered again.
    others.retain(|o| !refused(ledger, t, o));
    Some(Item { account, parts, charges: shown_of(ledger, std::slice::from_ref(t)), others: shown_of(ledger, &others), ..Item::new(code) })
}

/// The list of work from the ledger alone.
pub fn todo_of(ledger: &Ledger, year: i32) -> TodoView {
    let mut lists: BTreeMap<i32, Todo> = (year - 2..=year + 2).map(|y| (y, ledger.todo(y))).collect();
    let asked_in_year: BTreeMap<String, i32> = [year - 1, year, year + 1]
        .into_iter()
        .flat_map(|y| ledger.rows(y))
        .map(|r| (r.id.as_str().to_owned(), asked_in(ledger, &lists, r)))
        .collect();
    let here = |id: &str| asked_in_year.get(id).is_none_or(|y| *y == year);
    let list = lists.remove(&year).unwrap_or_default();
    let mut first: Vec<Item> = list.whose.into_iter().map(|(a, card)| whose(&a, card)).collect();
    if list.own_return {
        first.push(Item::new(Code::OwnReturn));
    }
    first.extend(list.sources.iter().map(|s| Item {
        account: Some(s.account.as_str().to_owned()),
        ending: s.through.as_deref().and_then(ending_of),
        charges: shown_of(ledger, &s.charges),
        ..Item::new(Code::WhichSource)
    }));
    first.extend(list.routes.iter().map(|r| {
        // His answer about the route settles the rows on its other side too.
        let other_side: BTreeSet<TransactionId> = r.charges.iter().flat_map(|t| candidates(ledger, t)).collect();
        Item {
            account: Some(r.account.as_str().to_owned()),
            accounts: ids(&r.to),
            charges: shown_of(ledger, &r.charges),
            others: shown_of(ledger, &other_side.into_iter().collect::<Vec<_>>()),
            ..Item::new(Code::Route)
        }
    }));
    let mut then: Vec<Item> = Vec::new();
    // Pay or moved is one question for each shop.
    let mut pay: BTreeSet<(AccountId, Option<String>)> = BTreeSet::new();
    for t in list.held.iter().filter(|t| here(t.as_str())) {
        let Some(item) = held_item(ledger, t) else { continue };
        if item.code == Code::PayOrMoved {
            let Some(row) = ledger.row(t) else { continue };
            let shop = (row.account.clone(), row.texts.first().cloned());
            if !pay.insert(shop) {
                let same = |i: &&mut Item| i.code == Code::PayOrMoved && i.charges.first().is_some_and(|c| {
                    c.account == row.account.as_str() && c.text.as_ref() == row.texts.first()
                });
                if let Some(at) = then.iter_mut().find(same) {
                    at.charges.extend(item.charges);
                    at.others.extend(item.others);
                }
                continue;
            }
        }
        then.push(item);
    }
    then.extend(list.checks.iter().map(|t| Item { charges: shown_of(ledger, std::slice::from_ref(t)), ..Item::new(Code::Payee) }));
    then.extend(beside(ledger, year));
    // A charge is asked about in one place: the earlier question keeps it. A question that cannot
    // be built keeps none.
    let mut asked: BTreeSet<String> = BTreeSet::new();
    let mut app_names = Vec::new();
    for question in &list.apps {
        if let Some(built) = app_name(ledger, question) {
            asked.extend(question.frees.iter().map(|t| t.as_str().to_owned()));
            app_names.push(built);
        }
    }
    // What another year asks is not asked here too.
    for item in first.iter_mut().chain(&mut then) {
        let had = !item.charges.is_empty();
        item.charges.retain(|c| here(&c.id));
        if item.code == Code::Route {
            item.others.retain(|c| here(&c.id));
        }
        if had && item.charges.is_empty() {
            item.others.clear();
        }
    }
    first.retain(|i| i.code != Code::Route || !i.charges.is_empty());
    then.retain(|i| !i.charges.is_empty());
    let mut first = once(&mut asked, first);
    for route in first.iter_mut().filter(|i| i.code == Code::Route) {
        route.others.retain(|c| asked.insert(c.id.clone()));
    }
    let mut then = once(&mut asked, then);
    for row in ledger.rows(year) {
        let at = asked_in_year.get(row.id.as_str()).copied().unwrap_or(year);
        if at != year && asked.insert(row.id.as_str().to_owned()) {
            let others = shown_of(ledger, &candidates(ledger, &row.id));
            then.push(Item { year: Some(at), charges: vec![shown(row)], others, ..Item::new(Code::WaitingAnswer) });
        }
    }
    let mut unasked = |found: &[Group]| -> Vec<GroupView> {
        let mut views: Vec<GroupView> = found.iter().map(|g| group(ledger, g)).collect();
        views.iter_mut().for_each(|v| v.charges.retain(|c| asked.insert(c.id.clone())));
        views.retain(|v| !v.charges.is_empty());
        views
    };
    let (suggested, groups) = (unasked(&list.suggested), unasked(&list.groups));
    then.extend(left_over(ledger, year, &asked));
    TodoView { year, app_names, first, suggested, groups, then, also_changed: Vec::new() }
}

/// Nothing that is not counted may be out of sight: what no question above holds is asked alone.
fn left_over(ledger: &Ledger, year: i32, asked: &BTreeSet<String>) -> Vec<Item> {
    let mut out = Vec::new();
    for row in ledger.rows(year).into_iter().filter(|r| !asked.contains(r.id.as_str())) {
        let places = ledger.why(&row.id);
        let held = places.iter().any(|p| matches!(p.0, Place::Held(_)));
        if !held && !places.iter().any(|p| p.0 == Place::NotFiled) {
            continue;
        }
        // Held without a question of its own: the papers say which.
        let code = if held { Code::Held } else { Code::NoName };
        let alone = || Item { charges: vec![shown(row)], ..Item::new(code) };
        out.push(held_item(ledger, &row.id).unwrap_or_else(alone));
    }
    out
}


