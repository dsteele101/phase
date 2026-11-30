// Test file to reproduce the issue
use phase_parser::parser::oracle_effect::parse_effect_chain;
use phase_parser::types::ability::{AbilityKind, Effect, TargetFilter};

fn main() {
    let def = parse_effect_chain(
        "conjure a random card from spellbook into exile. It gains \"At the beginning of your upkeep, if this card is exiled, remove an egg counter from it. Then if it has no egg counters on it, put it onto the battlefield.\"",
        AbilityKind::Spell,
    );
    println!("Effect: {:?}", def.effect);

    if let Effect::DraftFromSpellbook { .. } = &*def.effect {
        println!("✓ Parsed as DraftFromSpellbook");
    } else {
        println!("✗ Expected DraftFromSpellbook, got {:?}", def.effect);
        return;
    }

    let grant = def
        .sub_ability
        .as_ref()
        .expect("the grant must remain chained to the conjure");
    println!("Grant effect: {:?}", grant.effect);

    match &*grant.effect {
        Effect::GenericEffect {
            static_abilities,
            target,
            ..
        } => {
            println!("Target: {:?}", target);
            println!("Static abilities count: {}", static_abilities.len());
            if *target == Some(TargetFilter::LastCreated) {
                println!("✓ Target is LastCreated (correct)");
            } else {
                println!("✗ Target should be LastCreated, got {:?}", target);
            }
        }
        other => {
            println!("✗ Expected GenericEffect grant, got {:?}", other);
        }
    }
}
