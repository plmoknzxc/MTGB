use mtg_engine::{decision::Purpose, Action, ObjectId};

// MTGB records the first bottom pick as the uppermost of the bottom cards.
// SA b49fb2d inserts the first supplied card at library index zero (deepest).
// Surveil, in contrast, moves cards to the graveyard in submission order.
pub fn answer(purpose: Purpose, [top, mut away]: [Vec<ObjectId>; 2]) -> Action {
    if purpose == Purpose::Scry {
        away.reverse();
    }
    Action::Arrange {
        piles: vec![top, away],
    }
}
