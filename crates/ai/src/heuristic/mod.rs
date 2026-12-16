//! Эвристический бот.
//!
//! Бот видит только свой запрос решения и свой вид партии, как человек, и выбирает один
//! из перечисленных ядром вариантов. Каждое решение он принимает заново по виду партии:
//! своей памяти между решениями у него нет, кроме счётчика решений, из которого выводится
//! случайность. Поэтому после загрузки сохранения бот ходит так же, как без перерыва.
//!
//! Модули:
//!
//! - [`weights`]: все веса в одном месте;
//! - `know`: вид партии, разложенный для вопросов (области, угрозы, ценность миров);
//! - `eval`: оценка позиции и упрощённое применение команды к копии вида партии;
//! - `combat`: оценка боя розыгрышем и решения в бою;
//! - `orders`: планирование, раскрытие, исполнение или отказ от приказа;
//! - `advance`: наступление и орбитальный удар;
//! - `economy`: развёртывание, господство, способности фракций, лавка улучшений;
//! - `refresh`: события, шторм, замыслы, улучшения приказов и прочие мелкие решения;
//! - `setup`: полная процедура подготовки поля;
//! - `generic`: запасной выбор для видов решений без своей политики.
//!
//! Политика каждого вида решения описана в `docs/ai.md`.

mod advance;
mod combat;
mod economy;
mod eval;
mod generic;
mod know;
mod orders;
mod refresh;
mod setup;
pub mod weights;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use stars_core::content::Content;
use stars_core::rng::Rng;
use stars_core::session::Participant;
use stars_core::view::GameView;
use stars_core::{Command, DecisionKind, DecisionRequest};

use know::Know;

/// Уровень сложности.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Easy,
    Normal,
    Hard,
}

/// Чем уровни отличаются друг от друга. Ресурсов и подглядывания уровни не дают.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    /// В скольких решениях из тысячи бот выбирает случайный вариант.
    pub blunder: u32,
    /// Размах случайной добавки к оценкам вариантов (в очках).
    pub noise: i32,
    /// Сколько розыгрышей боя на одну оценку.
    pub samples: u32,
    /// Учитывает ли бот угрозы своим областям (оборона, отход, уход последнего отряда).
    pub threats: bool,
    /// Перепроверяет ли бот лучшие варианты, применяя их к копии вида партии и оценивая
    /// получившуюся позицию.
    pub lookahead: bool,
}

impl Level {
    pub fn params(self) -> Params {
        match self {
            Level::Easy => Params {
                blunder: 200,
                noise: 60,
                samples: 4,
                threats: false,
                lookahead: false,
            },
            Level::Normal => Params {
                blunder: 40,
                noise: 20,
                samples: 10,
                threats: true,
                lookahead: false,
            },
            Level::Hard => Params {
                blunder: 0,
                noise: 6,
                samples: 24,
                threats: true,
                lookahead: true,
            },
        }
    }
}

/// Всё, что нужно политике для одного решения.
#[derive(Debug)]
pub(crate) struct Ctx<'a> {
    pub know: Know<'a>,
    pub rng: Rng,
    pub params: Params,
}

impl Ctx<'_> {
    /// Случайная добавка к оценке в пределах уровня.
    pub fn noise(&mut self) -> i32 {
        jitter(&mut self.rng, self.params.noise)
    }
}

/// Случайная добавка в пределах `-n..=n`.
pub(crate) fn jitter(rng: &mut Rng, n: i32) -> i32 {
    if n <= 0 {
        return 0;
    }
    let span = u32::try_from(2 * n + 1).unwrap_or(1);
    rng.below(span) as i32 - n
}

/// Эвристический бот.
#[derive(Debug, Clone)]
pub struct HeuristicBot {
    content: Arc<Content>,
    level: Level,
    seed: u64,
    /// Сколько решений бот уже принял в этой партии.
    decisions: u64,
}

/// Перемешать зерно и номер решения (splitmix64).
fn mix(seed: u64, n: u64) -> u64 {
    let mut z = seed ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

impl HeuristicBot {
    pub fn new(content: Arc<Content>, level: Level, seed: u64) -> Self {
        Self::resumed(content, level, seed, 0)
    }

    /// Бот, который уже принял `decisions` решений: продолжение сохранённой партии.
    pub fn resumed(content: Arc<Content>, level: Level, seed: u64, decisions: u64) -> Self {
        Self {
            content,
            level,
            seed,
            decisions,
        }
    }

    pub fn level(&self) -> Level {
        self.level
    }

    /// Решение без случайных промахов уровня: для тестов политик.
    pub(crate) fn decide_with(
        content: &Content,
        params: Params,
        rng: Rng,
        request: &DecisionRequest,
        view: &GameView,
    ) -> Command {
        let mut ctx = Ctx {
            know: Know::new(content, view, request.seat),
            rng,
            params,
        };
        policy(&mut ctx, request)
    }
}

/// Решения, где случайный промах лёгкого уровня портил бы игру бессмысленно (подготовка
/// и вынужденные шаги), промахами не затрагиваются.
fn may_blunder(kind: &DecisionKind) -> bool {
    !matches!(
        kind,
        DecisionKind::SetupTile { .. }
            | DecisionKind::SetupCell { .. }
            | DecisionKind::SetupOrientation { .. }
            | DecisionKind::SetupForces { .. }
            | DecisionKind::SetupObjective { .. }
            | DecisionKind::SetupStorm
            | DecisionKind::DestroyExcess { .. }
    )
}

/// Выбрать вариант по виду решения.
fn policy(ctx: &mut Ctx<'_>, request: &DecisionRequest) -> Command {
    match &request.kind {
        DecisionKind::PlaceOrder { .. } => orders::place(ctx, request),
        DecisionKind::RevealOrder => orders::reveal(ctx, request),
        DecisionKind::ExecuteOrDefer { system, kind } => {
            orders::execute_or_defer(ctx, request, *system, *kind)
        }
        DecisionKind::DeployUnits { system, .. } => economy::deploy_units(ctx, request, *system),
        DecisionKind::DeployStructure { system, .. } => {
            economy::deploy_structure(ctx, request, *system)
        }
        DecisionKind::ChooseAsset { .. } => economy::choose_asset(ctx, request),
        DecisionKind::FactionAbility { system } => economy::faction_ability(ctx, request, *system),
        DecisionKind::BuyUpgrades { .. } => economy::buy_upgrades(ctx, request),
        DecisionKind::MoveShips { system } | DecisionKind::MoveGroundUnits { system } => {
            advance::move_units(ctx, request, *system)
        }
        DecisionKind::OrbitalStrike { .. } => advance::orbital_strike(ctx, request),
        DecisionKind::DestroyExcess { .. } => refresh::destroy_excess(ctx, request),
        DecisionKind::CommitReinforcements { max, .. } => {
            combat::reinforcements(ctx, request, *max)
        }
        DecisionKind::ChooseCombatCard { .. } => combat::choose_card(ctx, request),
        DecisionKind::AssignDamage { damage, .. } => combat::assign_damage(ctx, request, *damage),
        DecisionKind::Retreat { from } => combat::retreat(ctx, request, *from),
        DecisionKind::CardAbility { .. } => combat::card_ability(ctx, request),
        DecisionKind::ChooseEventCard { .. } => refresh::choose_event_card(ctx, request),
        DecisionKind::MoveStorm { moves, .. } => refresh::move_storm(ctx, request, moves),
        DecisionKind::ResolveEvent { card } => refresh::resolve_event(ctx, request, card),
        DecisionKind::UseScheme { card } => refresh::use_scheme(ctx, request, card),
        DecisionKind::UseOrderUpgrade { .. } => refresh::use_order_upgrade(ctx, request),
        DecisionKind::DestroyForUpgrade { .. } => refresh::destroy_for_upgrade(ctx, request),
        DecisionKind::ChoosePlayer => refresh::choose_player(ctx, request),
        DecisionKind::LoseAsset { .. } => refresh::lose_asset(ctx, request),
        DecisionKind::SetupTile { .. } => setup::tile(ctx, request),
        DecisionKind::SetupCell { .. } => setup::cell(ctx, request),
        DecisionKind::SetupOrientation { layouts, .. } => setup::orientation(ctx, request, layouts),
        DecisionKind::SetupForces { system, .. } => setup::forces(ctx, request, *system),
        DecisionKind::SetupObjective { system } => setup::objective(ctx, request, *system),
        DecisionKind::SetupStorm => setup::storm(ctx, request),
        // Вид решения, которого бот ещё не знает: запасной выбор.
        #[allow(unreachable_patterns)]
        _ => generic::choose(ctx, request),
    }
}

impl Participant for HeuristicBot {
    fn decide(&mut self, request: &DecisionRequest, view: &GameView) -> Command {
        let mut rng = Rng::from_seed(mix(self.seed, self.decisions));
        self.decisions += 1;
        let options = &request.options;
        if options.len() == 1 {
            return options[0].clone();
        }
        let params = self.level.params();
        if params.blunder > 0 && may_blunder(&request.kind) && rng.below(1000) < params.blunder {
            return crate::simple::pick(&mut rng, options).clone();
        }
        let command = Self::decide_with(&self.content, params, rng, request, view);
        if options.contains(&command) {
            command
        } else {
            // Политика не должна выходить за варианты; если вышла — запасной случайный.
            let mut rng = Rng::from_seed(mix(self.seed ^ 1, self.decisions));
            crate::simple::pick(&mut rng, options).clone()
        }
    }
}
