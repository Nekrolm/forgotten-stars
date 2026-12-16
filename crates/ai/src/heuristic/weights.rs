//! Все веса эвристического бота в одном месте.
//!
//! Шкала: одно снабжение стоит около 10 очков. Веса подобраны по смыслу, а не по массовым
//! прогонам: настройка по турнирам ботов отложена до поздних этапов (см. `docs/ai.md`).
//! Числа целые, чтобы решения не зависели от платформы.

/// Веса оценки и политик.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weights {
    // --- Цели и победа ---
    /// Собрать ещё одну свою цель (не победную).
    pub objective: i32,
    /// Добавка к цели к восьмому раунду: чем позже, тем дороже очки.
    pub objective_late_bonus: i32,
    /// Собрать цель, которая приносит победу.
    pub winning_objective: i32,
    /// Держать мир с чужой целью: соперник её не соберёт.
    pub deny_objective: i32,
    /// То же, когда сопернику до победы не хватает одной цели.
    pub deny_winning: i32,

    // --- Миры и постройки ---
    pub world_base: i32,
    /// Доход мира за один раунд; считается не больше чем на `income_horizon` раундов.
    pub income_per_round: i32,
    pub income_horizon: i32,
    pub asset_icon: i32,
    pub world_capacity: i32,
    /// Пустота сама по себе почти ничего не стоит: путь и удар.
    pub void_worth: i32,
    pub city_held: i32,
    pub factory_held: i32,
    pub bastion_held: i32,

    // --- Отряды ---
    /// Ценность отряда: за единицу цены, силы и за кузню.
    pub unit_cost: i32,
    pub unit_strength: i32,
    pub unit_forge: i32,

    // --- Ресурсы ---
    pub materiel: i32,
    pub asset_token: i32,

    // --- Наступление ---
    /// Наименьшая вероятность победы в бою (в тысячных), при которой бот нападает без
    /// цели на кону.
    pub attack_min_win: i32,
    /// То же, когда на кону цель или победа.
    pub attack_min_win_objective: i32,
    /// Доля убитых чужих отрядов в оценке боя (в процентах от их ценности).
    pub kill_share: i32,
    /// Доля своих потерь в оценке боя (в процентах).
    pub loss_share: i32,
    /// Ценность орбитального удара за ожидаемую единицу урона.
    pub strike_damage: i32,
    /// Доля (в процентах) прироста близости к целям, которую получает отряд, сделав шаг
    /// к ним: так бот подтягивает силы к своим целям за несколько раундов.
    pub approach: i32,
    /// Сколько отрядов за наступление идут на сближение.
    pub approach_units: usize,

    // --- Приказы ---
    /// Сколько стоит отложить приказ на колоду событий: лишняя карта события.
    pub defer: i32,
    /// Бонус за жетон поверх чужого приказа, грозящего своим областям.
    pub block_stack: i32,
    /// Добавка к порядку раскрытия: развёртывание раньше наступления.
    pub reveal_deploy_first: i32,
    /// Скидка раскрытию жетона, который держит под собой чужой приказ.
    pub reveal_blocker_delay: i32,
    /// Ценность развёртывания за одно потраченное снабжение.
    pub deploy_per_materiel: i32,
    /// Добавка за развёртывание в системе под угрозой.
    pub deploy_threatened: i32,

    // --- Постройки ---
    /// Город, поднимающий уровень командования до 1, 2 и 3.
    pub city_level: [i32; 3],
    pub factory_new_system: i32,
    pub bastion_objective: i32,
    /// Запас снабжения, который бот бережёт на отряды при покупке улучшений.
    pub reserve_for_units: i32,

    // --- Бой ---
    /// Значки карты в бою: атака, защита, дух.
    pub icon_offence: i32,
    pub icon_defence: i32,
    pub icon_morale: i32,
    /// Способность карты в среднем (если её нельзя оценить точнее).
    pub card_ability: i32,

    // --- Шторм ---
    /// Ценность перекрытой штормом границы, по которой соперник грозит своему.
    pub storm_block: i32,
}

/// Веса по умолчанию.
pub const W: Weights = Weights {
    objective: 400,
    objective_late_bonus: 200,
    winning_objective: 3000,
    deny_objective: 120,
    deny_winning: 1200,

    world_base: 30,
    income_per_round: 10,
    income_horizon: 4,
    asset_icon: 20,
    world_capacity: 4,
    void_worth: 6,
    city_held: 70,
    factory_held: 40,
    bastion_held: 20,

    unit_cost: 10,
    unit_strength: 5,
    unit_forge: 6,

    materiel: 8,
    asset_token: 12,

    attack_min_win: 600,
    attack_min_win_objective: 400,
    kill_share: 60,
    loss_share: 100,
    strike_damage: 14,
    approach: 40,
    approach_units: 3,

    defer: 15,
    block_stack: 40,
    reveal_deploy_first: 30,
    reveal_blocker_delay: 60,
    deploy_per_materiel: 9,
    deploy_threatened: 40,

    city_level: [140, 110, 60],
    factory_new_system: 60,
    bastion_objective: 50,
    reserve_for_units: 5,

    icon_offence: 12,
    icon_defence: 10,
    icon_morale: 7,
    card_ability: 8,

    storm_block: 40,
};
