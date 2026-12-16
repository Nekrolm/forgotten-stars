//! Движение штормов в фазе обновления.
//!
//! Шторм лежит вдоль целой стороны системы и сдвигается на одну систему в одном из восьми
//! направлений, сохраняя ориентацию: вертикальный шторм остаётся вертикальным. Направление
//! по диагонали сдвигает его сразу по обеим осям. Шторм не уходит за край поля, не встаёт
//! на сторону, занятую другим штормом, и за одну фазу обновления двигается не больше раза.
//! Карта события показывает два допустимых направления; игрок обязан передвинуть
//! какой-нибудь шторм в одном из них, если такой ход вообще есть.

use serde::{Deserialize, Serialize};

use crate::board::Border;
use crate::state::GameState;

/// Направление движения шторма. Север сверху, `y` растёт на юг.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

impl Direction {
    pub const ALL: [Direction; 8] = [
        Direction::North,
        Direction::NorthEast,
        Direction::East,
        Direction::SouthEast,
        Direction::South,
        Direction::SouthWest,
        Direction::West,
        Direction::NorthWest,
    ];

    /// Сдвиг по осям в системах.
    pub fn delta(self) -> (i8, i8) {
        match self {
            Direction::North => (0, -1),
            Direction::NorthEast => (1, -1),
            Direction::East => (1, 0),
            Direction::SouthEast => (1, 1),
            Direction::South => (0, 1),
            Direction::SouthWest => (-1, 1),
            Direction::West => (-1, 0),
            Direction::NorthWest => (-1, -1),
        }
    }
}

/// Сторона, на которую попадёт шторм после сдвига. `None`, если координаты уходят в минус.
/// Есть ли такая сторона на поле, проверяет [`legal_moves`].
pub fn shifted(border: Border, direction: Direction) -> Option<Border> {
    let (dx, dy) = direction.delta();
    let shift = |value: u8, delta: i8| value.checked_add_signed(delta);
    Some(match border {
        Border::Vertical { x, y } => Border::Vertical {
            x: shift(x, dx)?,
            y: shift(y, dy)?,
        },
        Border::Horizontal { x, y } => Border::Horizontal {
            x: shift(x, dx)?,
            y: shift(y, dy)?,
        },
    })
}

/// Все допустимые ходы штормами в указанных направлениях: шторм и направление.
/// Пусто, если двигать нечего; тогда шторм не двигается.
pub fn legal_moves(state: &GameState, directions: &[Direction]) -> Vec<(Border, Direction)> {
    let board = state.board();
    let borders = board.borders();
    let mut moves = Vec::new();
    for &storm in board.storms() {
        if state.moved_storms.contains(&storm) {
            continue;
        }
        for &direction in directions {
            let Some(to) = shifted(storm, direction) else {
                continue;
            };
            if borders.contains(&to) && !board.has_storm(to) && !moves.contains(&(storm, direction))
            {
                moves.push((storm, direction));
            }
        }
    }
    moves
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storms_keep_orientation_and_move_by_one_system() {
        let vertical = Border::Vertical { x: 1, y: 0 };
        assert_eq!(
            shifted(vertical, Direction::South),
            Some(Border::Vertical { x: 1, y: 1 })
        );
        assert_eq!(
            shifted(vertical, Direction::East),
            Some(Border::Vertical { x: 2, y: 0 })
        );
        assert_eq!(
            shifted(vertical, Direction::SouthWest),
            Some(Border::Vertical { x: 0, y: 1 })
        );
        assert_eq!(shifted(vertical, Direction::North), None);
        let horizontal = Border::Horizontal { x: 0, y: 1 };
        assert_eq!(
            shifted(horizontal, Direction::NorthEast),
            Some(Border::Horizontal { x: 1, y: 0 })
        );
    }

    #[test]
    fn every_direction_has_its_opposite() {
        for direction in Direction::ALL {
            let (dx, dy) = direction.delta();
            assert!(
                Direction::ALL
                    .iter()
                    .any(|other| other.delta() == (-dx, -dy))
            );
            assert_ne!((dx, dy), (0, 0));
        }
    }
}
