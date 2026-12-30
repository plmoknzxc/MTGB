//! Exercise every seat using the shipping AI and build the human choices at
//! the same decisions. Keep the real worker's "at least one human" invariant.
#![allow(dead_code, unused_imports)]
#[path = "../src/arrange.rs"]
mod arrange;
#[path = "../src/cycling.rs"]
mod cycling;
#[cfg(test)]
#[path = "../src/four_seats.rs"]
mod four_seats;
#[path = "../src/payment.rs"]
mod payment;
#[path = "../src/practice.rs"]
mod practice;
#[path = "../src/settlement.rs"]
mod settlement;
mod wire {
    include!("../src/wire.rs");
    pub fn play(raw: &str, row: &mut Value) -> Result<(), Box<dyn std::error::Error>> {
        let s: Start = serde_json::from_str(raw)?;
        let fmt = s.format_id.as_deref().unwrap_or("none");
        let limited = matches!(
            fmt,
            "sealed"
                | "sealed-m12"
                | "sealed-m13"
                | "sealed-m14"
                | "draft"
                | "cube"
                | "rochester"
                | "rochester-cube"
                | "omniscience-draft"
        );
        let (mut g, mut ids) = practice::start_session(
            &s.decks,
            s.seed as u64,
            PlayerId(s.first_player_seat.checked_sub(1).ok_or("first")?),
            s.starting_life,
            limited,
            fmt,
            s.two_headed_giant,
            s.no_shuffle,
            s.use_ante,
            s.commander_event.as_deref().unwrap_or(""),
            s.expedition.as_ref(),
            s.session_options,
        )?;
        let mut mem = LibraryMemory::default();
        let mut delay = practice::modes_live::before_companions(&g);
        let mut turn_start = 0;
        let mut turn = 0;
        let mut problems = Vec::new();
        let mut signatures = std::collections::BTreeSet::new();
        let trace = std::env::var_os("SA_STRESS_TRACE").is_some();
        let mut moves = std::collections::VecDeque::with_capacity(6);
        for step in 0..12000 {
            if delay && !practice::modes_live::before_companions(&g) {
                practice::register_companions(&mut g, &ids, &s.decks)?;
                delay = false;
            }
            if turn != g.turn {
                turn_start = step;
                turn = g.turn;
            }
            row["step"] = json!(step);
            row["turn"] = json!(turn);
            row["phase"] = json!(phase(g.step));
            if step - turn_start > 500 {
                return Err("single-turn budget".into());
            }
            let pending = g.pending();
            if let Decision::GameOver { winners } = pending {
                row["winners"] = json!(winners.iter().map(|p| p.0 + 1).collect::<Vec<_>>());
                row["status"] = json!("ended");
                row["life"] = json!(g.players.iter().map(|p| p.life).collect::<Vec<_>>());
                if !problems.is_empty() {
                    row["menu_errors"] = json!(problems);
                }
                return Ok(());
            }
            if mem.reveal.is_some() {
                mem.acknowledge();
                continue;
            }
            let who = pending.player().ok_or("missing actor")?;
            let source = match &pending {
                Decision::PickOptions { source, .. }
                | Decision::PickCards { source, .. }
                | Decision::PickNumber { source, .. }
                | Decision::PickTargets { source, .. } => *source,
                _ => None,
            };
            let name = source
                .map(|s| g.obj(s).card.name.clone())
                .unwrap_or_default();
            row["source"] = json!(name);
            row["seat"] = json!(who.0 + 1);
            let automatic = automatic_choice(&g, &pending, who);
            let auto = automatic.is_some();
            row["stage"] = json!("bot");
            let a = automatic.unwrap_or_else(|| practice::bot(&g, who));
            let id = match &a {
                Action::Cast { card, .. } => Some(*card),
                Action::Activate { source, .. } => Some(*source),
                _ => None,
            };
            let label = id.map(|id| g.obj(id).card.name.as_str()).unwrap_or("");
            let action = format!("{a:?}");
            let tag = action.split([' ', '{']).next().unwrap();
            let line = json!([turn, phase(g.step), who.0 + 1, tag, label]);
            if tag != "Pass" {
                if moves.len() == 6 {
                    moves.pop_front();
                }
                moves.push_back(line.clone());
            }
            if !matches!(a, Action::Pass) || step == 0 {
                row["last"] = json!(action.chars().take(450).collect::<String>());
                row["decision"] =
                    json!(format!("{pending:?}").chars().take(390).collect::<String>());
            }
            row["moves"] = line;
            if trace {
                eprintln!("{} {} {}", step, row["moves"], action);
            }
            if !auto
                && !matches!(&pending,Decision::DeclareAttackers{candidates,..} if candidates.is_empty())
            {
                row["stage"] = json!("menu");
                let result = practice::menu(&g, &Selection::default(), false);
                let error = match result {
                    Ok(m) if m.choices.is_empty() => Some(format!("empty {}", m.kind)),
                    Err(e) => Some(e),
                    _ => None,
                };
                if let Some(e) = error {
                    if signatures.insert((name.clone(), e.chars().take(38).collect::<String>())) {
                        let problem = json!({"error":e,"step":step,"decision":row["decision"],"at":row["moves"],"source":name});
                        if problems.is_empty() {
                            row["menu_error"] = problem.clone();
                        }
                        problems.push(problem);
                        row["menu_errors"] = json!(problems);
                    }
                }
            }
            row["stage"] = json!("submit");
            mem.submit(&mut g, &mut ids, who, a)?;
            if tag != "Pass" {
                row["recent"] = json!(moves);
            }
        }
        Err("game action budget".into())
    }
}
fn main() {
    let file = std::env::args_os().nth(1).expect("path to start.json");
    let raw = std::fs::read_to_string(file).unwrap();
    let mut row = serde_json::json!({"status":"error","stage":"setup"});
    let result =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| wire::play(&raw, &mut row)));
    match result {
        Ok(Ok(())) => {}
        Ok(Err(e)) => row["error"] = serde_json::json!(e.to_string()),
        Err(e) => {
            row["error"] = serde_json::json!(e
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| e.downcast_ref::<&str>().copied())
                .unwrap_or("panic"))
        }
    }
    println!("{row}");
    if row["status"] != "ended" || row.get("menu_error").is_some() {
        std::process::exit(1)
    }
}
