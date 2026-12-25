//! The filing commands: the shells only. What they do is in `intake/filing_calls.rs`, where the
//! tests reach it.
use crate::{
    filing::{Accepted, BookChoice, Call, Done, HeadingChoice, Look, Owns, Sorting, Sources, Split, Used},
    intake_commands::{with, Open},
};
use serde_json::Value;
use tauri::State;

async fn look(open: State<'_, Open>, look: Look) -> Result<Value, ()> {
    with(&open, move |intake| intake.look_up(look)).await
}
async fn change(open: State<'_, Open>, call: Call) -> Result<Done, ()> {
    with(&open, move |intake| intake.call(call)).await
}

#[tauri::command]
pub async fn year(open: State<'_, Open>, year: i32) -> Result<Value, ()> { look(open, Look::Year { year }).await }
#[tauri::command]
pub async fn todo(open: State<'_, Open>, year: i32) -> Result<Value, ()> { look(open, Look::Todo { year }).await }
#[tauri::command]
pub async fn transactions(open: State<'_, Open>, year: i32) -> Result<Value, ()> { look(open, Look::Transactions { year }).await }
#[tauri::command]
pub async fn coverage(open: State<'_, Open>, year: i32) -> Result<Value, ()> { look(open, Look::Coverage { year }).await }
#[tauri::command]
pub async fn rules(open: State<'_, Open>) -> Result<Value, ()> { look(open, Look::Rules {}).await }
#[tauri::command]
pub async fn would(open: State<'_, Open>, charge: String, used: Used, year: i32) -> Result<Value, ()> {
    look(open, Look::Would { charge, used, year }).await
}
#[tauri::command]
pub async fn answers(open: State<'_, Open>) -> Result<Value, ()> { look(open, Look::Answers {}).await }
#[tauri::command]
pub async fn years(open: State<'_, Open>) -> Result<Value, ()> { look(open, Look::Years {}).await }

#[tauri::command]
pub async fn certainty(open: State<'_, Open>) -> Result<Value, ()> { look(open, Look::Certainty {}).await }

#[tauri::command]
pub async fn past(open: State<'_, Open>) -> Result<Value, ()> { look(open, Look::Past {}).await }

#[tauri::command]
pub async fn past_year(open: State<'_, Open>, year: i32) -> Result<Value, ()> { look(open, Look::PastYear { year }).await }

#[tauri::command]
pub async fn detail(open: State<'_, Open>, charge: String) -> Result<Value, ()> { look(open, Look::Detail { charge }).await }

#[tauri::command]
pub async fn file(open: State<'_, Open>, charges: Vec<String>, used: Used, payee: Option<String>, offered: bool, on: Sorting) -> Result<Done, ()> {
    change(open, Call::File { charges, used, payee, offered, on }).await
}
#[tauri::command]
pub async fn split(open: State<'_, Open>, charges: Vec<String>, split: Split, reason: String, payee: Option<String>, on: Sorting) -> Result<Done, ()> {
    change(open, Call::Split { charges, split, reason, payee, on }).await
}
#[tauri::command]
pub async fn own(open: State<'_, Open>, accounts: Vec<Owns>, on: Sorting) -> Result<Done, ()> {
    change(open, Call::Own { accounts, on }).await
}
#[tauri::command]
pub async fn own_return(open: State<'_, Open>, says: bool, on: Sorting) -> Result<Done, ()> {
    change(open, Call::OwnReturn { says, on }).await
}
#[tauri::command]
pub async fn paid_from(open: State<'_, Open>, source: Sources, on: Sorting) -> Result<Done, ()> {
    change(open, Call::PaidFrom { source, on }).await
}
#[tauri::command]
pub async fn always(open: State<'_, Open>, charge: String, used: Used, on: Sorting) -> Result<Done, ()> {
    change(open, Call::Always { charge, used, on }).await
}
#[tauri::command]
pub async fn join(open: State<'_, Open>, a: String, b: String, same: bool, on: Sorting) -> Result<Done, ()> {
    change(open, Call::Join { a, b, same, on }).await
}
#[tauri::command]
pub async fn same_money(open: State<'_, Open>, a: String, b: String, on: Sorting) -> Result<Done, ()> {
    change(open, Call::SameMoney { a, b, on }).await
}
#[tauri::command]
pub async fn not_same(open: State<'_, Open>, pairs: Vec<[String; 2]>, on: Sorting) -> Result<Done, ()> {
    change(open, Call::NotSame { pairs, on }).await
}
#[tauri::command]
pub async fn no_statement(open: State<'_, Open>, account: String, from: String, to: Option<String>, on: Sorting) -> Result<Done, ()> {
    change(open, Call::NoStatement { account, from, to, on }).await
}
#[tauri::command]
pub async fn rename(open: State<'_, Open>, id: String, name: String, on: Sorting) -> Result<Done, ()> {
    change(open, Call::Rename { id, name, on }).await
}
#[tauri::command]
pub async fn category(open: State<'_, Open>, name: String, kind: String, on: Sorting) -> Result<Done, ()> {
    change(open, Call::Category { name, kind, on }).await
}
#[tauri::command]
pub async fn take_back(open: State<'_, Open>, answers: Vec<String>, on: Sorting) -> Result<Done, ()> {
    change(open, Call::TakeBack { answers, on }).await
}
#[tauri::command]
pub async fn that_payment(open: State<'_, Open>, charge: String, with: String, year: Option<i32>, seen: Option<String>) -> Result<Done, ()> {
    change(open, Call::ThatPayment { charge, with, year, seen }).await
}
#[tauri::command]
pub async fn accept(open: State<'_, Open>, groups: Vec<Accepted>, on: Sorting) -> Result<Done, ()> {
    change(open, Call::Accept { groups, on }).await
}
#[tauri::command]
pub async fn category_kind(open: State<'_, Open>, category: String, kind: String, on: Sorting) -> Result<Done, ()> {
    change(open, Call::CategoryKind { category, kind, on }).await
}
#[tauri::command]
pub async fn correct(open: State<'_, Open>, charge: String, amount: Option<String>, date: Option<String>, reason: String, turned: Option<bool>, on: Sorting) -> Result<Done, ()> {
    change(open, Call::Correct { charge, amount, date, reason, turned: turned.unwrap_or(false), on }).await
}
#[tauri::command(rename_all = "snake_case")]
pub async fn set_certainty(open: State<'_, Open>, at_least: u8, on: Sorting) -> Result<Done, ()> {
    change(open, Call::SetCertainty { at_least, on }).await
}
#[tauri::command]
pub async fn choose_books(open: State<'_, Open>, books: Vec<BookChoice>, last: Vec<String>) -> Result<Done, ()> {
    change(open, Call::ChooseBooks { books, last }).await
}
#[tauri::command]
pub async fn set_headings(open: State<'_, Open>, headings: Vec<HeadingChoice>) -> Result<Done, ()> {
    change(open, Call::SetHeadings { headings }).await
}
#[tauri::command]
pub async fn say_again(open: State<'_, Open>, year: i32, charges: Vec<String>, ask: bool, seen: Option<String>) -> Result<Done, ()> {
    change(open, Call::SayAgain { year, charges, ask, seen }).await
}
