//! Synthetic composition tests for the chosen-player Otherwise-branch context.
//! These are grammar witnesses, not claims that the synthetic spells are printed cards.
//!
//! CR 608.2c: a player chosen INSIDE an "Otherwise" branch is appended after the
//! players chosen before the conditional, so its `ChosenPlayer` index continues
//! the count. The two answers differ and the effect applies to the SECOND answer.

use std::collections::HashSet;

use engine::game::scenario::{GameRunner, GameScenario, P0, P1};
use engine::parser::parse_oracle_text;
use engine::types::ability::{ChoiceType, Effect, QuantityExpr};
use engine::types::actions::GameAction;
use engine::types::events::GameEvent;
use engine::types::game_state::{CastPaymentMode, GameRng, RandomDraw, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::phase::Phase;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
use rand::Rng;

const P2: PlayerId = PlayerId(2);

/// "Choose a player. If you control a creature, draw a card. Otherwise, choose a player to draw a card."
///
/// This tests the regular "Otherwise" connector. The first player choice (before the if)
/// should be index 0, and the player choice inside the Otherwise branch should be index 1.
const OTHERWISE_REGULAR: &str = "Choose a player. If you control a creature, draw a card. Otherwise, choose a player to draw a card.";

/// "Choose a player. If you don't control a creature, draw a card. Otherwise, choose a player to draw a card."
///
/// This tests the inverse-control "otherwise" connector ("If you don't control...").
/// The first player choice (before the if) should be index 0, and the player choice
/// inside the Otherwise branch should be index 1.
const OTHERWISE_INVERSE_CONTROL: &str = "Choose a player. If you don't control a creature, draw a card. Otherwise, choose a player to draw a card.";

fn seed_for(outcomes: &[bool]) -> u64 {
    (0..100_000)
        .find(|&seed| {
            let mut rng = GameRng::seed_from_u64(seed);
            outcomes
                .iter()
                .all(|&won| rng.draw(RandomDraw::Outcome).random_bool(0.5) == won)
        })
        .expect("the bounded seed search must find the required outcome sequence")
}

struct Game {
    runner: GameRunner,
    spell: ObjectId,
    events: Vec<GameEvent>,
}

impl Game {
    fn new(oracle: &str, with_creature: bool) -> Self {
        let mut scenario = GameScenario::new_n_player(3, 42);
        scenario.at_phase(Phase::PreCombatMain);
        if with_creature {
            scenario.add_creature(P1, "Test Bear", 2, 2);
        }
        // Give each player a library card to draw
        for (offset, player) in [P0, P1, P2].into_iter().enumerate() {
            scenario.add_card_to_library_top(player, &format!("Library Card {}", offset));
        }
        let spell = scenario
            .add_spell_to_hand_from_oracle(P1, "Context Test", false, oracle)
            .id();
        let mut runner = scenario.build();
        let state = runner.state_mut();
        state.active_player = P1;
        state.priority_player = P1;
        state.waiting_for = WaitingFor::Priority { player: P1 };
        Self {
            runner,
            spell,
            events: Vec::new(),
        }
    }

    fn act(&mut self, action: GameAction) {
        self.events.extend(
            self.runner
                .act(action)
                .expect("public game action succeeds")
                .events,
        );
    }

    fn cast_spell(&mut self) {
        let card_id = self.runner.state().objects[&self.spell].card_id;
        self.act(GameAction::CastSpell {
            object_id: self.spell,
            card_id,
            targets: vec![],
            payment_mode: CastPaymentMode::Auto,
        });
    }

    fn advance_to_first_choice(&mut self) {
        for _ in 0..12 {
            if !matches!(self.runner.state().waiting_for, WaitingFor::Priority { .. }) {
                break;
            }
            assert!(
                !self.runner.state().stack.is_empty(),
                "reach the first choice"
            );
            self.act(GameAction::PassPriority);
        }
    }

    fn choose_player(&mut self, expected_options: &[&str], answer: PlayerId) {
        let WaitingFor::NamedChoice {
            player,
            choice_type,
            options,
            ..
        } = &self.runner.state().waiting_for
        else {
            panic!(
                "required player choice: {:?}",
                self.runner.state().waiting_for
            );
        };
        assert_eq!(*player, P1);
        assert_eq!(*choice_type, ChoiceType::player());
        assert_eq!(options.len(), expected_options.len());
        assert_eq!(
            options.iter().map(String::as_str).collect::<HashSet<_>>(),
            expected_options.iter().copied().collect()
        );
        self.act(GameAction::ChooseOption {
            choice: answer.0.to_string(),
        });
    }

    fn advance_priority(&mut self) {
        for _ in 0..12 {
            if !matches!(self.runner.state().waiting_for, WaitingFor::Priority { .. }) {
                break;
            }
            self.act(GameAction::PassPriority);
        }
    }

    fn finish(&mut self) {
        for _ in 0..12 {
            if self.runner.state().stack.is_empty() {
                break;
            }
            assert!(matches!(
                self.runner.state().waiting_for,
                WaitingFor::Priority { .. }
            ));
            self.act(GameAction::PassPriority);
        }
        assert!(self.runner.state().stack.is_empty());
        assert!(self.runner.state().resolution_stack.is_empty());
        assert!(matches!(
            self.runner.state().waiting_for,
            WaitingFor::Priority { .. }
        ));
    }
}

/// Test that the regular Otherwise branch correctly continues the chosen-player index.
/// When the condition is FALSE (no creature controlled), the Otherwise branch executes
/// and its player choice should be index 1 (after the first choice at index 0).
#[test]
fn otherwise_regular_branch_continues_chosen_player_index() {
    // No creature for P1, so "if you control a creature" is false -> Otherwise executes
    let mut game = Game::new(OTHERWISE_REGULAR, false);
    game.cast_spell();
    game.advance_to_first_choice();

    // First player choice (before the if/otherwise) - index 0
    game.choose_player(&["0", "1", "2"], P0);

    // Condition resolves (false, no creature), Otherwise branch executes
    game.advance_priority();

    // Second choice: choose a player for Otherwise branch (should be index 1)
    let WaitingFor::NamedChoice {
        player,
        choice_type,
        options,
        ..
    } = &game.runner.state().waiting_for
    else {
        panic!("expected second player choice in Otherwise branch");
    };
    assert_eq!(*player, P1);
    assert_eq!(*choice_type, ChoiceType::player());
    assert_eq!(options.len(), 3);
    game.act(GameAction::ChooseOption {
        choice: P2.0.to_string(),
    });

    game.finish();

    // P2 should have drawn a card (second choice), not P0 (first choice)
    assert_eq!(game.runner.state().players[P2.0 as usize].hand.len(), 1);
    assert_eq!(game.runner.state().players[P0.0 as usize].hand.len(), 0);
}

/// Test that the inverse-control Otherwise branch correctly continues the chosen-player index.
/// When the condition is FALSE (we DO control a creature, so "don't control" is false),
/// the Otherwise branch executes and its player choice should be index 1.
#[test]
fn otherwise_inverse_control_branch_continues_chosen_player_index() {
    // WITH a creature for P1, so "if you don't control a creature" is false -> Otherwise executes
    let mut game = Game::new(OTHERWISE_INVERSE_CONTROL, true);
    game.cast_spell();
    game.advance_to_first_choice();

    // First player choice (before the if/otherwise) - index 0
    game.choose_player(&["0", "1", "2"], P0);

    // Condition resolves (false because we DO control a creature), Otherwise branch executes
    game.advance_priority();

    // Second choice: choose a player for Otherwise branch (should be index 1)
    let WaitingFor::NamedChoice {
        player,
        choice_type,
        options,
        ..
    } = &game.runner.state().waiting_for
    else {
        panic!("expected second player choice in Otherwise branch");
    };
    assert_eq!(*player, P1);
    assert_eq!(*choice_type, ChoiceType::player());
    assert_eq!(options.len(), 3);
    game.act(GameAction::ChooseOption {
        choice: P2.0.to_string(),
    });

    game.finish();

    // P2 should have drawn a card (second choice), not P0 (first choice)
    assert_eq!(game.runner.state().players[P2.0 as usize].hand.len(), 1);
    assert_eq!(game.runner.state().players[P0.0 as usize].hand.len(), 0);
}

/// Multiplayer test: regular Otherwise with opponent choice first (index 0),
/// then player choice in Otherwise branch (index 1).
const OTHERWISE_REGULAR_OPPONENT_FIRST: &str = "Choose an opponent. If you control a creature, draw a card. Otherwise, choose a player to draw a card.";

#[test]
fn otherwise_regular_opponent_then_player_continues_index() {
    // No creature for P1, so "if you control a creature" is false -> Otherwise executes
    let mut game = Game::new(OTHERWISE_REGULAR_OPPONENT_FIRST, false);
    game.cast_spell();
    game.advance_to_first_choice();

    // First choice: choose opponent (index 0)
    let WaitingFor::NamedChoice {
        player,
        choice_type,
        options,
        ..
    } = &game.runner.state().waiting_for
    else {
        panic!("expected opponent choice");
    };
    assert_eq!(*player, P1);
    assert_eq!(*choice_type, ChoiceType::opponent());
    assert_eq!(options.len(), 2); // P0 and P2
    game.act(GameAction::ChooseOption {
        choice: P0.0.to_string(),
    });

    // Condition resolves (false, no creature), Otherwise branch executes
    game.advance_priority();

    // Second choice: choose a player for Otherwise branch (should be index 1)
    let WaitingFor::NamedChoice {
        player,
        choice_type,
        options,
        ..
    } = &game.runner.state().waiting_for
    else {
        panic!("expected second player choice in Otherwise branch");
    };
    assert_eq!(*player, P1);
    assert_eq!(*choice_type, ChoiceType::player());
    assert_eq!(options.len(), 3);
    game.act(GameAction::ChooseOption {
        choice: P2.0.to_string(),
    });

    game.finish();

    // P2 should have drawn a card (second choice)
    assert_eq!(game.runner.state().players[P2.0 as usize].hand.len(), 1);
    assert_eq!(game.runner.state().players[P0.0 as usize].hand.len(), 0);
}

/// Multiplayer test: inverse-control Otherwise with opponent choice first (index 0),
/// then player choice in Otherwise branch (index 1).
const OTHERWISE_INVERSE_CONTROL_OPPONENT_FIRST: &str = "Choose an opponent. If you don't control a creature, draw a card. Otherwise, choose a player to draw a card.";

#[test]
fn otherwise_inverse_control_opponent_then_player_continues_index() {
    // WITH a creature for P1, so "if you don't control a creature" is false -> Otherwise executes
    let mut game = Game::new(OTHERWISE_INVERSE_CONTROL_OPPONENT_FIRST, true);
    game.cast_spell();
    game.advance_to_first_choice();

    // First choice: choose opponent (index 0)
    let WaitingFor::NamedChoice {
        player,
        choice_type,
        options,
        ..
    } = &game.runner.state().waiting_for
    else {
        panic!("expected opponent choice");
    };
    assert_eq!(*player, P1);
    assert_eq!(*choice_type, ChoiceType::opponent());
    assert_eq!(options.len(), 2); // P0 and P2
    game.act(GameAction::ChooseOption {
        choice: P0.0.to_string(),
    });

    // Condition resolves (false because we DO control a creature), Otherwise branch executes
    game.advance_priority();

    // Second choice: choose a player for Otherwise branch (should be index 1)
    let WaitingFor::NamedChoice {
        player,
        choice_type,
        options,
        ..
    } = &game.runner.state().waiting_for
    else {
        panic!("expected second player choice in Otherwise branch");
    };
    assert_eq!(*player, P1);
    assert_eq!(*choice_type, ChoiceType::player());
    assert_eq!(options.len(), 3);
    game.act(GameAction::ChooseOption {
        choice: P2.0.to_string(),
    });

    game.finish();

    // P2 should have drawn a card (second choice)
    assert_eq!(game.runner.state().players[P2.0 as usize].hand.len(), 1);
    assert_eq!(game.runner.state().players[P0.0 as usize].hand.len(), 0);
}
