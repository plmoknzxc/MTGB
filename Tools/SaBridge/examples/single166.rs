#[path = "../tests/support/single166.rs"]
mod single166;
fn main() {
    let mut db = mtgb_sa::catalog_db(&[]);
    let mut bad = 0;
    for p in mtgb_sa::CARDS
        .iter()
        .filter(|p| p.chain.is_some_and(|c| matches!(c.event, "single166"|"pairs167")))
    {
        eprintln!("TEST {}", p.name);
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            single166::verify(&mut db, p)
        }))
        .is_err()
        {
            bad += 1;
            eprintln!("FAILED_PROFILE {}", p.name)
        }
    }
    assert_eq!(bad, 0);
}
