//! Раунды, фазы и порядок хода.

use serde::{Deserialize, Serialize};

use crate::player::{MAX_PLAYERS, MIN_PLAYERS, Seat};

/// Партия длится не больше восьми раундов.
pub const LAST_ROUND: u8 = 8;
/// В фазе планирования каждый игрок кладёт ровно четыре приказа.
pub const ORDERS_PER_ROUND: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Подготовка партии по полной процедуре: системы, силы, цели и штормы. Идёт один раз
    /// до первого раунда.
    Setup,
    Planning,
    Operations,
    Refresh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundEnd {
    NextRound,
    /// Восьмой раунд завершён: победитель определяется по собранным целям.
    GameOver,
}

/// Счётчик раундов и право первого хода.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundTrack {
    round: u8,
    first_player: Seat,
    /// Места выбывших игроков. Они пропускаются в порядке хода.
    eliminated: Vec<Seat>,
    seats: u8,
}

impl RoundTrack {
    /// # Panics
    /// Если число игроков вне 2..=4 или первый игрок вне стола.
    pub fn new(players: usize, first_player: Seat) -> Self {
        assert!(
            (MIN_PLAYERS..=MAX_PLAYERS).contains(&players),
            "unsupported player count: {players}"
        );
        assert!(first_player.index() < players, "first player is not seated");
        Self {
            round: 1,
            first_player,
            eliminated: Vec::new(),
            seats: u8::try_from(players).expect("checked above"),
        }
    }

    pub fn round(&self) -> u8 {
        self.round
    }

    /// Перейти сразу к раунду: для тестов ядра.
    #[cfg(test)]
    pub(crate) fn set_round(&mut self, round: u8) {
        self.round = round;
    }

    pub fn first_player(&self) -> Seat {
        self.first_player
    }

    pub fn is_active(&self, seat: Seat) -> bool {
        seat.0 < self.seats && !self.eliminated.contains(&seat)
    }

    pub fn eliminate(&mut self, seat: Seat) {
        if self.is_active(seat) {
            self.eliminated.push(seat);
        }
    }

    /// Порядок хода в текущем раунде: от первого игрока по часовой стрелке, без выбывших.
    pub fn turn_order(&self) -> Vec<Seat> {
        (0..self.seats)
            .map(|offset| Seat((self.first_player.0 + offset) % self.seats))
            .filter(|&seat| self.is_active(seat))
            .collect()
    }

    /// Следующий за `seat` участник по часовой стрелке. `None`, если других не осталось.
    pub fn next_after(&self, seat: Seat) -> Option<Seat> {
        (1..self.seats)
            .map(|offset| Seat((seat.0 + offset) % self.seats))
            .find(|&candidate| self.is_active(candidate))
    }

    /// Конец раунда: право первого хода переходит соседу слева, счётчик раундов растёт.
    pub fn end_round(&mut self) -> RoundEnd {
        if let Some(next) = self.next_after(self.first_player) {
            self.first_player = next;
        }
        if self.round >= LAST_ROUND {
            return RoundEnd::GameOver;
        }
        self.round += 1;
        RoundEnd::NextRound
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_order_starts_from_first_player() {
        let track = RoundTrack::new(4, Seat(2));
        assert_eq!(track.turn_order(), [Seat(2), Seat(3), Seat(0), Seat(1)]);
    }

    #[test]
    fn first_player_passes_clockwise_each_round() {
        let mut track = RoundTrack::new(3, Seat(1));
        assert_eq!(track.end_round(), RoundEnd::NextRound);
        assert_eq!((track.round(), track.first_player()), (2, Seat(2)));
        track.end_round();
        assert_eq!(track.first_player(), Seat(0));
    }

    #[test]
    fn game_ends_after_round_eight() {
        let mut track = RoundTrack::new(2, Seat(0));
        for _ in 1..LAST_ROUND {
            assert_eq!(track.end_round(), RoundEnd::NextRound);
        }
        assert_eq!(track.round(), LAST_ROUND);
        assert_eq!(track.end_round(), RoundEnd::GameOver);
        assert_eq!(track.round(), LAST_ROUND);
    }

    #[test]
    fn eliminated_players_are_skipped() {
        let mut track = RoundTrack::new(4, Seat(0));
        track.eliminate(Seat(1));
        assert_eq!(track.turn_order(), [Seat(0), Seat(2), Seat(3)]);
        track.end_round();
        assert_eq!(track.first_player(), Seat(2));
    }

    #[test]
    fn last_survivor_has_no_successor() {
        let mut track = RoundTrack::new(2, Seat(0));
        track.eliminate(Seat(1));
        assert_eq!(track.next_after(Seat(0)), None);
        track.end_round();
        assert_eq!(track.first_player(), Seat(0));
    }

    #[test]
    #[should_panic(expected = "unsupported player count")]
    fn rejects_five_players() {
        let _ = RoundTrack::new(5, Seat(0));
    }
}
