//! Private observations are framed separately from the match protocol. Only
//! the authority consumes them. A normal SA invocation produces none.
use super::{phase, practice::Printings};
use mtg_engine::{card::CardType, Game, ObjectId};
use serde_json::{json, Value};
use std::{collections::HashSet, io::{self, Write}};

#[derive(Default)]
pub(super) struct Audit {
    active: bool,
    seen: HashSet<ObjectId>,
    seq: usize,
}

impl Audit {
    pub(super) fn begin(enabled: bool) -> io::Result<Self> {
        if enabled { writeln!(io::stdout().lock(), "@audit ready")?; }
        Ok(Self { active: enabled, seq: 1, ..Self::default() })
    }

    pub(super) fn drain(&mut self, game: &mut Game, ids: &Printings, finished: bool) -> io::Result<()> {
        if !self.active { return Ok(()); }
        let Some(frames) = game.library_snapshots() else {
            self.active = false;
            writeln!(io::stdout().lock(), "@audit overflow")?;
            return Ok(());
        };
        if frames.is_empty() && !finished { return Ok(()); }
        let mut stream = io::stdout().lock();
        let first = self.seq + 1;
        for frame in frames {
            let mut identities = Vec::new();
            let mut identify = |mut id: ObjectId| {
                while let Some(old) = game.obj(id).moved_from { id = old; }
                // Wire card IDs are one-based, while engine object IDs start at zero.
                if self.seen.insert(id) {
                    let obj = game.obj(id);
                    identities.push(json!({"id": id.0+1, "printing": ids.audit_key(id),
                        "name": obj.card.name, "land": obj.card.types.has(CardType::Land)}));
                }
                id.0 + 1
            };
            let library = frame.order.iter().copied().map(&mut identify).collect::<Vec<_>>();
            self.seq += 1;
            let mut event = json!({
                "type": match (frame.draw,frame.before.is_some()) {
                    (false,false) => "shuffle_before", (false,true) => "shuffle_after",
                    (true,false) => "draw_before", (true,true) => "draw_after",
                },
                "seq": self.seq, "gameInstance": 1, "seat": frame.player.0 + 1,
                "turn": frame.turn, "phase": phase(frame.step),
                "sourceId": frame.cause.map(&mut identify)
            });
            if let Some(before) = frame.before {
                event["beforeSeq"] = json!(first + before);
            }
            if frame.draw {
                event["fromBottom"] = Value::Bool(frame.bottom);
                if frame.before.is_some() {
                    event["drawn"] = match frame.drawn {
                        Some((id,zone)) => json!([{"id": identify(id), "zone": format!("{zone:?}")}]),
                        None => json!([]),
                    };
                } else {
                    event["expectedId"] = json!(if frame.bottom { library.last() } else { library.first() });
                }
            }
            event["library"] = json!(library);
            if !identities.is_empty() { event["identities"] = Value::Array(identities); }
            write!(stream, "@audit ")?;
            serde_json::to_writer(&mut stream, &event)?;
            stream.write_all(b"\n")?;
        }
        if finished { writeln!(stream,"@audit ended")?; }
        stream.flush()
    }
}
