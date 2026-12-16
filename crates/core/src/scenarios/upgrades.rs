//! Лавка улучшений приказа стратегии: покупка боевых карт с заменой, возврат базовой карты,
//! улучшения приказов, причины недоступности в запросе и в виде партии.

use crate::combat::CombatCardId;
use crate::content::OrderUpgradeId;
use crate::decision::{Command, DecisionKind, Unavailable, UpgradeOffer};
use crate::event::EventKind;
use crate::orders::OrderKind;
use crate::pieces::StructureKind;
use crate::testkit::{CHOIR, Scenario, WARDENS, kinds};

fn card(id: &str) -> CombatCardId {
    CombatCardId(id.into())
}

fn buy(id: &str, replace: &str) -> Command {
    Command::BuyCombatUpgrade {
        card: card(id),
        replace: card(replace),
    }
}

/// Стражи раскрывают стратегию дома с запасом снабжения и тремя городами (уровень
/// командования 3).
fn strategize(materiel: u8, cities: usize) -> Scenario {
    let mut scenario = Scenario::duel();
    let osselun = scenario.world("osselun");
    let existing = scenario.state().pieces().command_level(WARDENS) as usize;
    for _ in existing..cities {
        scenario.structure(WARDENS, StructureKind::City, osselun);
    }
    scenario.set_materiel(WARDENS, materiel);
    let home = scenario.system("home-wardens");
    scenario.reveal(WARDENS, home, OrderKind::Strategize);
    scenario
}

fn offers(scenario: &Scenario) -> (Vec<UpgradeOffer>, Vec<UpgradeOffer>) {
    match scenario.request(WARDENS).kind {
        DecisionKind::BuyUpgrades { combat, orders, .. } => (combat, orders),
        other => panic!("not a shop: {other:?}"),
    }
}

fn offer<'a>(offers: &'a [UpgradeOffer], id: &str) -> &'a UpgradeOffer {
    offers.iter().find(|o| o.id == id).expect("offered")
}

fn has_resolved(events: &[EventKind]) -> bool {
    events.iter().any(|e| {
        matches!(
            e,
            EventKind::OrderResolved {
                kind: OrderKind::Strategize,
                ..
            }
        )
    })
}

fn copies(scenario: &Scenario, id: &str) -> usize {
    scenario
        .state()
        .player(WARDENS)
        .combat_deck
        .iter()
        .filter(|c| c.0 == id)
        .count()
}

/// Инварианты колод и улучшений. Позиция теста собрана в обход ходов, поэтому прочие
/// проверки (жетоны приказов, постройки) здесь не к месту.
fn assert_deck_invariants(scenario: &Scenario) {
    let errors = crate::invariants::check(&scenario.game)
        .err()
        .unwrap_or_default();
    let deck: Vec<_> = errors
        .iter()
        .filter(|e| e.contains("combat") || e.contains("upgrade") || e.contains("deck"))
        .collect();
    assert!(deck.is_empty(), "{deck:?}");
}

#[test]
fn a_combat_upgrade_replaces_both_copies_of_one_card_and_the_deck_is_reshuffled() {
    let mut scenario = strategize(10, 3);
    let (combat, orders) = offers(&scenario);
    assert_eq!(combat.len(), 14);
    assert_eq!(orders.len(), 5);
    assert_eq!(
        offer(&combat, "far_watch").unavailable,
        Some(Unavailable::Owned)
    );
    let colossus = offer(&combat, "colossus_dawn");
    assert_eq!(
        (colossus.level, colossus.cost, colossus.unavailable),
        (3, 6, None)
    );
    // Купить можно, заменив любую из пяти карт колоды.
    let options = scenario.options(WARDENS);
    let replacements = options
        .iter()
        .filter(
            |o| matches!(o, Command::BuyCombatUpgrade { card: c, .. } if c.0 == "colossus_dawn"),
        )
        .count();
    assert_eq!(replacements, 5);
    let events = kinds(&scenario.play(WARDENS, buy("colossus_dawn", "far_watch")));
    assert!(events.contains(&EventKind::CombatUpgradePurchased {
        seat: WARDENS,
        card: card("colossus_dawn"),
        replaced: card("far_watch"),
        materiel: 6
    }));
    assert!(events.contains(&EventKind::CombatDeckShuffled { seat: WARDENS }));
    let player = scenario.state().player(WARDENS);
    assert_eq!(player.materiel.amount(), 4);
    assert_eq!(player.combat_deck.len(), 10);
    assert!(player.deck_cards.contains(&card("colossus_dawn")));
    assert!(!player.deck_cards.contains(&card("far_watch")));
    assert_eq!(
        (
            copies(&scenario, "colossus_dawn"),
            copies(&scenario, "far_watch")
        ),
        (2, 0)
    );
    // Боевое улучшение за приказ одно: лавка ждёт только улучшение приказа.
    let (combat, _) = offers(&scenario);
    assert_eq!(
        offer(&combat, "closed_ranks").unavailable,
        Some(Unavailable::Purchased)
    );
    assert!(
        scenario
            .options(WARDENS)
            .iter()
            .all(|o| !matches!(o, Command::BuyCombatUpgrade { .. }))
    );
    assert_deck_invariants(&scenario);
}

#[test]
fn a_removed_basic_card_returns_to_the_market_for_free() {
    let mut scenario = strategize(6, 3);
    // Снабжения не осталось ни на одно улучшение приказа: лавка закрылась сама.
    let events = kinds(&scenario.play(WARDENS, buy("colossus_dawn", "far_watch")));
    assert!(has_resolved(&events));
    // Вид партии показывает лавку и состав колоды каждому игроку.
    let view = scenario.game.view(CHOIR);
    let wardens = &view.players[WARDENS.index()];
    assert!(wardens.deck_cards.contains(&card("colossus_dawn")));
    let far_watch = offer(&wardens.combat_market, "far_watch");
    assert_eq!((far_watch.cost, far_watch.unavailable), (0, None));
    assert_eq!(
        offer(&wardens.combat_market, "beacon_barrage").unavailable,
        Some(Unavailable::Materiel)
    );
    assert_eq!(
        offer(&wardens.combat_market, "colossus_dawn").unavailable,
        Some(Unavailable::Owned)
    );
    assert_deck_invariants(&scenario);
}

#[test]
fn command_level_and_materiel_limit_the_market() {
    let scenario = strategize(2, 0);
    let (combat, orders) = offers(&scenario);
    // Уровень 0: доступны только карты без требования, и только по карману.
    assert_eq!(offer(&combat, "watch_shadows").unavailable, None);
    assert_eq!(offer(&combat, "closed_ranks").unavailable, None);
    assert_eq!(
        offer(&combat, "unbroken_vow").unavailable,
        Some(Unavailable::CommandLevel)
    );
    assert_eq!(offer(&orders, "searing_volley").unavailable, None);
    assert_eq!(
        offer(&orders, "stronghold_refit").unavailable,
        Some(Unavailable::CommandLevel)
    );
    let scenario = strategize(1, 1);
    let (combat, orders) = offers(&scenario);
    assert_eq!(
        offer(&combat, "closed_ranks").unavailable,
        Some(Unavailable::Materiel)
    );
    assert_eq!(
        offer(&orders, "stronghold_refit").unavailable,
        Some(Unavailable::Materiel)
    );
}

#[test]
fn one_upgrade_of_each_kind_per_strategize_and_order_upgrades_are_kept() {
    let mut scenario = strategize(10, 3);
    let upgrade = OrderUpgradeId("searing_volley".into());
    let events = kinds(&scenario.play(
        WARDENS,
        Command::BuyOrderUpgrade {
            upgrade: upgrade.clone(),
        },
    ));
    assert!(events.contains(&EventKind::OrderUpgradePurchased {
        seat: WARDENS,
        upgrade: upgrade.clone(),
        materiel: 1
    }));
    let (_, orders) = offers(&scenario);
    assert_eq!(
        offer(&orders, "searing_volley").unavailable,
        Some(Unavailable::Owned)
    );
    assert_eq!(
        offer(&orders, "bastion_forges").unavailable,
        Some(Unavailable::Purchased)
    );
    // После второй покупки лавка закрывается сама, и приказ уходит на колоду событий.
    let events = kinds(&scenario.play(WARDENS, buy("watch_shadows", "silent_snare")));
    assert!(events.contains(&EventKind::OrderResolved {
        seat: WARDENS,
        system: scenario.system("home-wardens"),
        kind: OrderKind::Strategize,
        to_event_deck: true
    }));
    let view = scenario.game.view(CHOIR);
    let wardens = &view.players[WARDENS.index()];
    assert_eq!(wardens.order_upgrades.len(), 1);
    assert_eq!(
        (
            &wardens.order_upgrades[0].upgrade,
            wardens.order_upgrades[0].used
        ),
        (&upgrade, false)
    );
    assert_deck_invariants(&scenario);
}

#[test]
fn no_shop_without_forces_in_the_system() {
    let mut scenario = Scenario::duel();
    let n04 = scenario.system("n04");
    let events = scenario.reveal(WARDENS, n04, OrderKind::Strategize);
    assert!(kinds(&events).contains(&EventKind::OrderResolved {
        seat: WARDENS,
        system: n04,
        kind: OrderKind::Strategize,
        to_event_deck: true
    }));
}
