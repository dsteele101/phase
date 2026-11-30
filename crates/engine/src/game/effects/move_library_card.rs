use crate::game::quantity::resolve_quantity_with_targets;
use crate::game::replacement::{self, ReplacementResult};
use crate::game::zone_pipeline::{self, BatchMoveResult, ZoneMoveRequest};
use crate::types::ability::{Effect, EffectError, EffectKind, LibraryPosition, ResolvedAbility};
use crate::types::events::GameEvent;
use crate::types::game_state::GameState;
use crate::types::identifiers::ObjectId;
use crate::types::proposed_event::ProposedEvent;
use crate::types::zones::Zone;

/// CR 701.17a + CR 401.2: Move a card from a specific position in a player's
/// library to a zone. Generalizes "put the bottom card of your library into
/// your graveyard" (Grenzo, Dungeon Warden) and similar effects that operate
/// on library edges other than the top. `position` selects the library edge;
/// `count` allows multiple cards (default 1); `destination` is the target zone.
/// Not "mill" per CR 701.17a (which is top-only); this is a distinct action.
pub fn resolve(
    state: &mut GameState,
    ability: &ResolvedAbility,
    events: &mut Vec<GameEvent>,
) -> Result<(), EffectError> {
    let (num_cards, destination, position, target_player, face_down) = match &ability.effect {
        Effect::MoveLibraryCard {
            count,
            destination,
            target,
            position,
            face_down,
        } => (
            resolve_quantity_with_targets(state, count, ability).max(0) as usize,
            *destination,
            *position,
            super::resolve_player_for_context_ref(state, ability, target),
            *face_down,
        ),
        _ => (
            1,
            Zone::Graveyard,
            LibraryPosition::Bottom,
            Some(ability.controller),
            false,
        ),
    };

    let Some(target_player) = target_player else {
        state.last_effect_count = Some(0);
        return Ok(());
    };

    let proposed = ProposedEvent::MoveLibraryCard {
        player_id: target_player,
        count: num_cards as u32,
        position,
        destination,
        face_down,
        applied: Default::default(),
    };

    match replacement::replace_event(state, proposed, events) {
        ReplacementResult::Execute(event) => {
            if !apply_move_library_card_after_replacement(state, event, events)? {
                return Ok(());
            }
        }
        ReplacementResult::Prevented => {}
        ReplacementResult::NeedsChoice(player) => {
            state.waiting_for =
                crate::game::replacement::replacement_choice_waiting_for(player, state);
            return Ok(());
        }
    }

    events.push(GameEvent::EffectResolved {
        kind: EffectKind::from(&ability.effect),
        source_id: ability.source_id,
        subject: None,
    });

    Ok(())
}

/// Apply an accepted MoveLibraryCard event after replacement effects have
/// had a chance to modify the count.
///
/// Returns `true` when every moved card was delivered, `false` when a per-card
/// `Moved` replacement surfaced a CR 616.1 ordering choice that parked the batch.
fn apply_move_library_card_after_replacement(
    state: &mut GameState,
    event: ProposedEvent,
    events: &mut Vec<GameEvent>,
) -> Result<bool, EffectError> {
    let ProposedEvent::MoveLibraryCard {
        player_id,
        count,
        position,
        destination,
        face_down,
        ..
    } = event
    else {
        return Ok(true);
    };

    let player = state
        .players
        .iter()
        .find(|p| p.id == player_id)
        .ok_or(EffectError::PlayerNotFound)?;

    let library = state.library_of(player.id);
    let count = (count as usize).min(library.len());

    let cards_to_move: Vec<_> = match position {
        LibraryPosition::Top => library.iter().take(count).copied().collect(),
        LibraryPosition::Bottom => library.iter().rev().take(count).copied().collect(),
        LibraryPosition::NthFromTop { n } => {
            if n as usize <= library.len() {
                vec![library[n as usize - 1]]
            } else {
                vec![]
            }
        }
        LibraryPosition::BeneathTop { depth } => {
            let idx = depth as usize;
            if idx < library.len() {
                vec![library[idx]]
            } else {
                vec![]
            }
        }
    };

    state.last_effect_count = Some(cards_to_move.len() as i32);

    let reqs: Vec<ZoneMoveRequest> = cards_to_move
        .iter()
        .map(|&obj_id| {
            let mut req = ZoneMoveRequest::effect(obj_id, destination, obj_id);
            req.face_down = face_down;
            req
        })
        .collect();

    let delivered = matches!(
        zone_pipeline::move_objects_simultaneously_then(state, reqs, None, events),
        BatchMoveResult::Done
    );

    Ok(delivered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::effects::resolve_ability_chain;
    use crate::game::zones::create_object;
    use crate::types::ability::{
        AbilityDefinition, AbilityKind, Effect, LibraryPosition, QuantityExpr, TargetFilter,
        TargetRef,
    };
    use crate::types::identifiers::{CardId, ObjectId};
    use crate::types::player::PlayerId;
    use crate::types::zones::Zone;

    fn make_move_library_card_ability(
        num_cards: u32,
        position: LibraryPosition,
        destination: Zone,
        targets: Vec<TargetRef>,
    ) -> ResolvedAbility {
        ResolvedAbility::new(
            Effect::MoveLibraryCard {
                count: QuantityExpr::Fixed {
                    value: num_cards as i32,
                },
                target: TargetFilter::Any,
                destination,
                position,
                face_down: false,
            },
            targets,
            ObjectId(100),
            PlayerId(0),
        )
    }

    #[test]
    fn move_bottom_card_to_graveyard() {
        let mut state = GameState::new_two_player(42);
        for i in 0..5 {
            create_object(
                &mut state,
                CardId(i + 1),
                PlayerId(1),
                format!("Card {}", i),
                Zone::Library,
            );
        }
        let bottom_card = state.players[1].library[0];

        let ability = make_move_library_card_ability(
            1,
            LibraryPosition::Bottom,
            Zone::Graveyard,
            vec![TargetRef::Player(PlayerId(1))],
        );
        let mut events = Vec::new();

        resolve(&mut state, &ability, &mut events).unwrap();

        assert_eq!(state.players[1].library.len(), 4);
        assert_eq!(state.players[1].graveyard.len(), 1);
        assert!(state.players[1].graveyard.contains(&bottom_card));
    }

    #[test]
    fn move_top_card_to_graveyard() {
        let mut state = GameState::new_two_player(42);
        for i in 0..5 {
            create_object(
                &mut state,
                CardId(i + 1),
                PlayerId(1),
                format!("Card {}", i),
                Zone::Library,
            );
        }
        let top_card = state.players[1].library[4];

        let ability = make_move_library_card_ability(
            1,
            LibraryPosition::Top,
            Zone::Graveyard,
            vec![TargetRef::Player(PlayerId(1))],
        );
        let mut events = Vec::new();

        resolve(&mut state, &ability, &mut events).unwrap();

        assert_eq!(state.players[1].library.len(), 4);
        assert_eq!(state.players[1].graveyard.len(), 1);
        assert!(state.players[1].graveyard.contains(&top_card));
    }

    #[test]
    fn move_with_empty_library_does_nothing() {
        let mut state = GameState::new_two_player(42);
        assert!(state.players[1].library.is_empty());

        let ability = make_move_library_card_ability(
            1,
            LibraryPosition::Bottom,
            Zone::Graveyard,
            vec![TargetRef::Player(PlayerId(1))],
        );
        let mut events = Vec::new();

        let result = resolve(&mut state, &ability, &mut events);
        assert!(result.is_ok());
        assert!(state.players[1].graveyard.is_empty());
    }
}
