//! The invented household of `synth --family` (T9), fed through intake as the program feeds it and answered through the
//! same commands as a person answers it on the page: the pictures are taken of what this leaves.
use super::{engine_tests::{open, put, states, work}, exports_tests::reply, fixture::Home, engine::Intake, Code};
use crate::filing::{Call, Done, Look};
use harvest_synth::family::family;
use serde_json::{json, Value};

fn call(intake: &Intake, what: Value) -> Done {
    let call: Call = serde_json::from_value(what).expect("a command of the page");
    let done = intake.call(call);
    assert!(matches!(done, Done::Stored { .. }), "{done:?}");
    done
}
fn on() -> Value {
    json!({ "year": 2025 })
}
fn todo(intake: &Intake) -> Value {
    intake.look_up(Look::Todo { year: 2025 })
}
fn year(intake: &Intake) -> Value {
    intake.look_up(Look::Year { year: 2025 })
}
fn share(year: &Value) -> f64 {
    year["share"].as_f64().unwrap_or(0.0)
}
fn text(v: &Value) -> &str {
    v.as_str().expect("text")
}

/// The family as the shop list of Needs review shows it: its names, and the ids of the payments of each.
fn groups(todo: &Value) -> Vec<(String, Vec<String>)> {
    todo["groups"].as_array().expect("groups").iter().chain(todo["suggested"].as_array().expect("suggested"))
        .map(|g| (text(&g["charges"][0]["text"]).to_owned(), g["charges"].as_array().unwrap().iter().map(|c| text(&c["id"]).to_owned()).collect()))
        .collect()
}

#[test]
fn the_family_is_sorted_as_a_person_sorts_it() {
    let home = Home::new();
    let intake = open(&home);
    let family = family(2025, 2025);
    for (name, bytes) in &family.files {
        put(&home.inbox(), name, bytes);
    }
    work(&home, &intake);
    // Documents: the list the bank wrote proves nothing by itself, and he says it is whole.
    let asked = intake.questions();
    assert_eq!(asked.iter().map(|q| (q.code, q.name.as_str())).collect::<Vec<_>>(), [(Code::NotProven, "checking 2025.csv")]);
    let q = &asked[0];
    assert!(matches!(intake.answer(&q.id, &q.ask, reply(q, None, true)), super::questions::Done::Click { click: Some(_), .. }));
    work(&home, &intake);
    assert!(intake.questions().is_empty());
    let docs = states(&home);
    let refused: Vec<&str> = docs.iter().filter(|(_, s)| matches!(s, harvest_core::model::State::Refused { .. })).map(|(n, _)| n.as_str()).collect();
    assert_eq!(refused, ["card august (1).pdf", "costs 2024.xlsx"], "the cut paper and the past workbook wait for him");

    // Needs review, the first section: whose accounts, the rental's return, and money between his accounts.
    let t = todo(&intake);
    let first = t["first"].as_array().expect("first").clone();
    let codes: Vec<&str> = first.iter().map(|f| text(&f["code"])).collect();
    assert_eq!(codes.iter().filter(|c| **c == "whose_account").count(), 3, "{codes:?}");
    assert_eq!(codes.iter().filter(|c| **c == "route").count(), 2, "the top-ups of the app and the payments of the card: {codes:?}");
    let mut owned = vec![];
    for f in first.iter().filter(|f| f["code"] == "whose_account") {
        owned.push(json!({ "account": f["account"], "choice": "both" }));
    }
    call(&intake, json!({ "cmd": "own", "args": { "accounts": owned, "on": on() } }));
    call(&intake, json!({ "cmd": "own_return", "args": { "says": false, "on": on() } }));
    for f in first.iter().filter(|f| f["code"] == "route") {
        let charge = &f["charges"][0]["id"];
        call(&intake, json!({ "cmd": "always", "args": { "charge": charge, "used": { "used": "transfer", "to": f["accounts"] }, "on": on() } }));
    }
    work(&home, &intake);
    let t = todo(&intake);
    let still: Vec<&str> = t["first"].as_array().unwrap().iter().map(|f| text(&f["code"])).collect();
    assert!(still.iter().all(|c| *c == "past_books"), "only the workbook is left of the first section: {still:?}");
    let names: Vec<String> = groups(&t).into_iter().map(|g| g.0).collect();
    for word in ["ONLINE PAYMENT THANK YOU", "LAKEVIEW CARD PAYMENT", "PAYAPP TOP UP", "PAYAPP TRANSFER"] {
        assert!(!names.iter().any(|n| n == word), "{word} is a shop of his: {names:?}");
    }
    assert_eq!(names.len(), 29, "the shops of the household, and no other: {names:?}");

    // The shops, as `pictures.mjs` answers them (`pictures-plan.json`): the rule and the split first, then the most money first.
    let plan: Value = serde_json::from_str(include_str!("../../../smoke/pictures-plan.json")).expect("the plan");
    let (rule, split) = (text(&plan["rule"]).to_owned(), text(&plan["split"]["shop"]).to_owned());
    let has = |list: &str, shop: &str| plan[list].as_array().unwrap().iter().any(|x| x == shop);
    let mut made: Vec<String> = vec![];
    let mut category = |intake: &Intake, name: &str, income: bool| -> String {
        let find = |intake: &Intake| year(intake)["categories"].as_array().unwrap().iter().find(|c| c["name"] == name).map(|c| text(&c["id"]).to_owned());
        if let Some(id) = find(intake) {
            return id;
        }
        call(intake, json!({ "cmd": "category", "args": { "name": name, "kind": if income { "income" } else { "expense" }, "on": on() } }));
        made.push(name.to_owned());
        find(intake).expect("the category is there")
    };
    let mut done: Vec<String> = vec![];
    loop {
        let t = todo(&intake);
        let all = groups(&t);
        let first: Vec<String> = [rule.clone(), split.clone()].into_iter().chain(plan["also"].as_array().unwrap().iter().map(|a| text(a).to_owned())).collect();
        let pick = first.into_iter().find(|m| !done.contains(m) && all.iter().any(|g| &g.0 == m)).or_else(|| {
            if share(&year(&intake)) >= 70.0 {
                return None;
            }
            all.iter().map(|g| g.0.clone()).find(|n| !done.contains(n) && !has("open", n))
        });
        let Some(shop) = pick else { break };
        let ids = all.iter().find(|g| g.0 == shop).unwrap().1.clone();
        if shop == split {
            let c = category(&intake, text(&plan["split"]["category"]), false);
            let percent: u32 = text(&plan["split"]["share"]).parse::<u32>().unwrap() * 100;
            call(&intake, json!({ "cmd": "split", "args": { "charges": ids, "split": { "percent": { "percent": percent, "category": c } }, "reason": plan["split"]["why"], "on": on() } }));
        } else if has("personal", &shop) {
            call(&intake, json!({ "cmd": "file", "args": { "charges": ids, "used": { "used": "personal" }, "offered": false, "on": on() } }));
        } else {
            let name = plan["filing"][&shop].as_str().unwrap_or("Supplies").to_owned();
            let c = category(&intake, &name, has("income", &name));
            let used = json!({ "used": "business", "category": c });
            call(&intake, json!({ "cmd": "file", "args": { "charges": ids, "used": used, "offered": false, "on": on() } }));
            if shop == rule {
                // The page offers the rule: its tick is there.
                let would = intake.look_up(Look::Would { charge: ids[0].clone(), used: serde_json::from_value(used.clone()).unwrap(), year: 2025 });
                assert_eq!(would["offered"], true, "{would}");
                call(&intake, json!({ "cmd": "always", "args": { "charge": ids[0], "used": used, "on": on() } }));
            }
        }
        done.push(shop);
        work(&home, &intake);
    }
    let y = year(&intake);
    // What the pictures show: money in and out, nothing negative, no word of a bank as a shop, and what is left to answer.
    let money = |k: &str| text(&y[k]).parse::<f64>().unwrap();
    assert!(money("income") > 10_000.0 && money("expenses") > 3_000.0, "{y}");
    assert!(made.contains(&"Supplies".to_owned()), "Supplies is there for the review picture: {made:?}");
    assert!(done.contains(&"RIVER HARDWARE".to_owned()) && done.contains(&split) && done.contains(&rule));
    let left: Vec<String> = groups(&todo(&intake)).into_iter().map(|g| g.0).collect();
    assert!(left.contains(&"FIELDWAY MARKET".to_owned()), "the shop of the review picture is open: {left:?}");
    assert!(todo(&intake)["first"].as_array().unwrap().iter().all(|f| f["code"] == "past_books"));
    assert!((70.0..=85.0).contains(&share(&y)), "share {}", y["share"]);
    // For the stand-in of the pictures: what the page would be told (`FAMILY_DUMP=<folder>`).
    if let Ok(folder) = std::env::var("FAMILY_DUMP") {
        let one = |name: &str, v: Value| std::fs::write(format!("{folder}/{name}.json"), serde_json::to_string(&v).unwrap()).unwrap();
        one("year", year(&intake));
        one("todo", todo(&intake));
        one("coverage", intake.look_up(Look::Coverage { year: 2025 }));
        one("documents", serde_json::to_value(intake.documents()).unwrap());
    }
}
