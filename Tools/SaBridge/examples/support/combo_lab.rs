//! Execute explicit boards. The same input serves as a standalone reproducer.
use super::*;
use std::{cell::RefCell, io::Write};

thread_local! {
    static SITE: RefCell<String> = RefCell::new(String::new());
}

fn check(db: &mut CardDb, input: &Value) -> Value {
    let seats = input["seats"].as_u64().expect("missing seat count") as usize;
    assert!(matches!(seats, 2 | 4));
    let spec = &input["spec"];
    let family = spec["family"].as_str().expect("missing family");
    let mut row = json!({"key":input["key"],"seats":seats,"stage":"setup",
                         "paths":[],"actions":[],"family":family});
    SITE.with(|s| s.borrow_mut().clear());
    let result = catch_unwind(AssertUnwindSafe(|| match family {
        "chain" => lab_chain::check(db, seats, spec, &mut row),
        "stack" => lab_stack::check(db, seats, spec, &mut row),
        "combat" => lab_combat::check(db, seats, spec, &mut row),
        "arena" => lab_arena::check(db, seats, spec, &mut row),
        "insight" => lab_insight::check(db, seats, spec, &mut row),
        _ => panic!("unknown family {family}"),
    }));
    match result {
        Ok((expected, actual)) => {
            row["status"] = json!(if expected == actual { "pass" } else { "mismatch" });
            row["expected"] = expected;
            row["actual"] = actual;
        }
        Err(e) => {
            row["status"] = json!("panic");
            row["site"] = SITE.with(|s| json!(*s.borrow()));
            row["error"] = json!(e
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| e.downcast_ref::<&str>().copied())
                .unwrap_or("unknown assertion")
                .chars()
                .take(1024)
                .collect::<String>());
        }
    }
    row
}

pub(super) fn run() {
    std::panic::set_hook(Box::new(|info| {
        if let Some(p) = info.location() {
            SITE.with(|s| *s.borrow_mut() = format!("{}:{}:{}", p.file(), p.line(), p.column()));
        }
    }));
    let mut db = practice::catalog_db(&[]);
    let mut output = std::io::stdout().lock();
    let mut failed = false;
    let mut count = 0;
    for line in std::io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line.unwrap()).expect("expected a JSON board");
        let row = check(&mut db, &input);
        failed |= row["status"] != "pass";
        writeln!(output, "{row}").unwrap();
        output.flush().unwrap();
        count += 1;
    }
    if failed || count == 0 {
        std::process::exit(1);
    }
}

pub(super) fn catalog() {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for p in practice::CARDS {
        writeln!(out, "{}", json!([p.name, p.zh, p.face_script(false)])).unwrap();
    }
    out.flush().unwrap();
}
