use kiln::{Insets, Runtime};
use serde_json::Value;
use todo::Todo;

fn app() -> Runtime<Todo> {
    let mut rt = Runtime::new("");
    rt.resize(393.0, 852.0, Insets { top: 59.0, left: 0.0, bottom: 34.0, right: 0.0 });
    rt
}

fn ls(rt: &mut Runtime<Todo>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

fn ok(rt: &mut Runtime<Todo>, id: &str) {
    let r: Value = serde_json::from_str(&rt.perform(id)).unwrap();
    assert_eq!(r["ok"], true, "{id}: {r}");
}

fn sees(rt: &mut Runtime<Todo>, text: &str) -> bool {
    ls(rt)["texts"].as_array().unwrap().iter().any(|t| t == text)
}

#[test]
fn starts_with_three_open_tasks() {
    let mut a = app();
    assert_eq!(ls(&mut a)["state"]["left"], 3);
    assert!(sees(&mut a, "3 left") && sees(&mut a, "Buy milk"));
}

#[test]
fn checking_off_filters_and_clearing() {
    let mut a = app();
    ok(&mut a, "Toggle:1");
    assert!(sees(&mut a, "2 left"));
    ok(&mut a, "Filter:Done");
    assert!(sees(&mut a, "Buy milk") && !sees(&mut a, "Ship it"));
    ok(&mut a, "Filter:Active");
    assert!(!sees(&mut a, "Buy milk") && sees(&mut a, "Ship it"));
    ok(&mut a, "Filter:All");
    ok(&mut a, "ClearDone");
    assert_eq!(ls(&mut a)["state"]["tasks"].as_array().unwrap().len(), 2);
}

#[test]
fn add_and_delete() {
    let mut a = app();
    ok(&mut a, "Add");
    assert!(sees(&mut a, "Task 4"));
    ok(&mut a, "Delete:2");
    let tasks = ls(&mut a)["state"]["tasks"].clone();
    assert!(tasks.as_array().unwrap().iter().all(|t| t["id"] != 2));
}

#[test]
fn clear_done_is_offered_only_when_something_is_done() {
    let mut a = app();
    let r: Value = serde_json::from_str(&a.perform("ClearDone")).unwrap();
    assert_eq!(r["ok"], false);
    ok(&mut a, "Toggle:3");
    ok(&mut a, "ClearDone");
}

#[test]
fn checking_a_task_animates_on_the_framework_clock() {
    let mut a = app();
    a.clock.set(5_000);
    a.dispatch(todo::Action::Toggle(1));
    a.frame();
    assert!(a.is_animating(), "the check mark grows in");
    a.clock.skip(1_000);
    a.frame();
    assert!(!a.is_animating());
}
