//! The filing commands: thin wrappers. Each runs on the worker, between the parts of long work.
use crate::{
    filing::{self, Ask, Code, Done, Owns, Read, Split, Used},
    intake_commands::Open,
    worker::Worker,
};
use harvest_core::file::ledger::Books;
use serde::Deserialize;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;

/// An error: the records are not open.
async fn read<T: Send + 'static>(worker: &Worker, job: impl FnOnce(&Books) -> Result<T, Code> + Send + 'static) -> Result<Read<T>, ()> {
    worker.ask(move |session| session.model().map(|books| job(books).into())).await.flatten().ok_or(())
}

/// The year he is sorting, and the other years' figures he has read.
#[derive(Deserialize)]
pub struct Sorting {
    year: i32,
    seen: Option<String>,
}

async fn change(worker: &Worker, ask: Ask, year: Option<i32>, seen: Option<String>) -> Result<Done, ()> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let job = move |session: &mut crate::worker::Session| {
        let done = session.model().map(|books| filing::change(books, &ask, year, seen.as_deref(), now));
        // A write that may have left the file ahead of the screen: the problem screen.
        if matches!(done, Some(Done::Refused { code: Code::Io, .. })) {
            session.broken();
        }
        done
    };
    worker.ask(job).await.flatten().ok_or(())
}

#[tauri::command]
pub async fn year(worker: State<'_, Worker>, year: i32) -> Result<Read<filing::YearView>, ()> {
    read(&worker, move |b| filing::year(b, year)).await
}
#[tauri::command]
pub async fn todo(worker: State<'_, Worker>, open: State<'_, Open>, year: i32) -> Result<Read<filing::TodoView>, ()> {
    let told = open.get().map(|intake| intake.told()).unwrap_or_default();
    read(&worker, move |b| filing::todo(b, year).map(|view| filing::with_told(b, view, told))).await
}
#[tauri::command]
pub async fn transactions(worker: State<'_, Worker>, year: i32) -> Result<Read<Vec<filing::TxView>>, ()> {
    read(&worker, move |b| filing::transactions(b, year)).await
}
#[tauri::command]
pub async fn coverage(worker: State<'_, Worker>, year: i32) -> Result<Read<filing::Coverage>, ()> {
    read(&worker, move |b| filing::coverage(b, year)).await
}
#[tauri::command]
pub async fn rules(worker: State<'_, Worker>) -> Result<Read<Vec<filing::RuleView>>, ()> {
    read(&worker, filing::rules).await
}
#[tauri::command]
pub async fn would(worker: State<'_, Worker>, charge: String, used: Used, year: i32) -> Result<Read<filing::Would>, ()> {
    read(&worker, move |b| filing::would(b, &charge, &used, year)).await
}

#[tauri::command]
pub async fn file(worker: State<'_, Worker>, charges: Vec<String>, used: Used, payee: Option<String>, offered: bool, on: Sorting) -> Result<Done, ()> {
    change(&worker, Ask::File { charges, used, payee, offered }, Some(on.year), on.seen).await
}
#[tauri::command]
pub async fn split(worker: State<'_, Worker>, charges: Vec<String>, split: Split, reason: String, on: Sorting) -> Result<Done, ()> {
    change(&worker, Ask::Split { charges, split, reason }, Some(on.year), on.seen).await
}
#[tauri::command]
pub async fn own(worker: State<'_, Worker>, accounts: Vec<Owns>, on: Sorting) -> Result<Done, ()> {
    change(&worker, Ask::Own { accounts }, Some(on.year), on.seen).await
}
#[tauri::command]
pub async fn own_return(worker: State<'_, Worker>, says: bool, on: Sorting) -> Result<Done, ()> {
    change(&worker, Ask::OwnReturn { says }, Some(on.year), on.seen).await
}
#[derive(Deserialize)]
pub struct Sources {
    charge: String,
    only_this: bool,
    to: Vec<String>,
    not_from: Vec<String>,
}
#[tauri::command]
pub async fn paid_from(worker: State<'_, Worker>, source: Sources, on: Sorting) -> Result<Done, ()> {
    let Sources { charge, only_this, to, not_from } = source;
    change(&worker, Ask::PaidFrom { charge, only_this, to, not_from }, Some(on.year), on.seen).await
}
#[tauri::command]
pub async fn always(worker: State<'_, Worker>, charge: String, used: Used, on: Sorting) -> Result<Done, ()> {
    change(&worker, Ask::Always { charge, used }, Some(on.year), on.seen).await
}
#[tauri::command]
pub async fn join(worker: State<'_, Worker>, a: String, b: String, same: bool, on: Sorting) -> Result<Done, ()> {
    change(&worker, Ask::Join { a, b, same }, Some(on.year), on.seen).await
}
#[tauri::command]
pub async fn same_money(worker: State<'_, Worker>, a: String, b: String, on: Sorting) -> Result<Done, ()> {
    change(&worker, Ask::SameMoney { a, b }, Some(on.year), on.seen).await
}
#[tauri::command]
pub async fn not_same(worker: State<'_, Worker>, pairs: Vec<[String; 2]>, on: Sorting) -> Result<Done, ()> {
    change(&worker, Ask::NotSame { pairs }, Some(on.year), on.seen).await
}
#[tauri::command]
pub async fn no_statement(worker: State<'_, Worker>, account: String, from: String, to: Option<String>, on: Sorting) -> Result<Done, ()> {
    change(&worker, Ask::NoStatement { account, from, to }, Some(on.year), on.seen).await
}
#[tauri::command]
pub async fn rename(worker: State<'_, Worker>, id: String, name: String, on: Sorting) -> Result<Done, ()> {
    change(&worker, Ask::Rename { id, name }, Some(on.year), on.seen).await
}
#[tauri::command]
pub async fn category(worker: State<'_, Worker>, name: String, kind: String, on: Sorting) -> Result<Done, ()> {
    change(&worker, Ask::Category { name, kind }, Some(on.year), on.seen).await
}
#[tauri::command]
pub async fn that_payment(worker: State<'_, Worker>, charge: String, with: String, year: Option<i32>, seen: Option<String>) -> Result<Done, ()> {
    // The Documents screen sorts no year.
    change(&worker, Ask::ThatPayment { charge, with }, year, seen).await
}
