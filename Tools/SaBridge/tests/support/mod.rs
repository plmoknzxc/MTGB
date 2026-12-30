// Attribution is collected only after the whole test process succeeds.
pub fn record(name: &str) {
    if std::env::var_os("MTGB_SA_EVIDENCE").is_some() {
        eprintln!(
            "MTGB_CASE\t{}\t{name}",
            std::thread::current().name().unwrap()
        );
    }
}

// Empty hits still put both cascade triggers above the creature spell.
#[allow(dead_code)]
pub fn resolve_double_cascade(g:&mut mtg_engine::Game) {
    use mtg_engine::{scenario, Decision};
    assert!(matches!(g.pending(), Decision::PickOptions{purpose:mtg_engine::decision::Purpose::TriggerOrder,..}));
    let mut triggers=0;
    for _ in 0..12 {
        if matches!(g.pending(),Decision::Priority{..}) {
            triggers=triggers.max(g.stack.len());
            if g.stack.len()==1 {assert_eq!(triggers,3);return;}
        }
        let (p,a)=scenario::default_answer(g).unwrap();
        g.submit(p,a).unwrap();
    }
    panic!("cascade did not resolve");
}
