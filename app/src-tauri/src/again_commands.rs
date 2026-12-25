//! The four commands of "Start over" and "Go back" (W3-help sections 4.2 and 9), as Tauri hands them over: wiring only.
//! What they do is in `again.rs`, which is tested.
use crate::{
    again::{close_for_restart, hand_over, said, word_is_clear},
    intake::{AgainLook, Code as IntakeCode},
    intake_commands::{with, Open, Or},
    updates::Updater,
    worker::{Code, Worker},
};
use harvest_core::vault::Wanted;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use tauri::{AppHandle, State};

/// How long intake may take to finish the file in hand.
const QUIET: Duration = Duration::from_secs(60);

/// Reads how much a start over clears and what the records he left are.
#[tauri::command]
pub async fn again_look(open: State<'_, Open>) -> Result<Or<AgainLook>, ()> {
    with(&open, |intake| intake.again_look().map_or(Or::Code { code: IntakeCode::ListUnread }, Or::Answer)).await
}

/// Whether the records are being put in order at the start. It does not wait for the worker.
#[tauri::command]
pub async fn again_waiting(worker: State<'_, Worker>) -> Result<bool, ()> {
    Ok(worker.putting_in_order())
}

#[tauri::command]
pub async fn again_start(word: String, open: State<'_, Open>, worker: State<'_, Worker>, updater: State<'_, Arc<Updater>>, app: AppHandle) -> Result<Value, ()> {
    if !word_is_clear(&word) {
        return Ok(json!({ "code": said(Code::WrongState) }));
    }
    run(&open, &worker, &updater, Wanted::Begin, app).await
}

#[tauri::command]
pub async fn again_back(head: String, open: State<'_, Open>, worker: State<'_, Worker>, updater: State<'_, Arc<Updater>>, app: AppHandle) -> Result<Value, ()> {
    let Some((length, head)) = open.get().and_then(|intake| intake.earlier_by(&head)) else {
        return Ok(json!({ "code": said(Code::EarlierGone) }));
    };
    run(&open, &worker, &updater, Wanted::Back { length, head }, app).await
}

async fn run(open: &Open, worker: &Worker, updater: &Arc<Updater>, wanted: Wanted, app: AppHandle) -> Result<Value, ()> {
    let (open, worker, updater) = (Arc::clone(open), worker.clone(), Arc::clone(updater));
    let code = tauri::async_runtime::spawn_blocking(move || hand_over(&open, &worker, &updater, &wanted, QUIET)).await.map_err(|_| ())?;
    if code == "started" {
        // The answer reaches the page first, which says that HARVEST closes now.
        let (restart, exit) = (app.clone(), app);
        std::thread::spawn(move || close_for_restart(|| restart.request_restart(), || exit.exit(0), std::thread::sleep));
    }
    Ok(json!({ "code": code }))
}

