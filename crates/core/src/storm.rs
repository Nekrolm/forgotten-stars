//! Движение штормов в фазе обновления.
//!
//! Шторм лежит вдоль целой стороны системы. Карта называет одно из восьми направлений.
//! Направление по стороне света сдвигает шторм на одну систему, ориентация сохраняется:
//! вертикальный шторм остаётся вертикальным. Направление по диагонали — поворот: шторм
//! переходит на одну из четырёх соседних сторон другой ориентации, тех, что сходятся с ним
//! в его концах; диагональ показывает, на какую (середина шторма сдвигается на полсистемы
//! по обеим осям). Шторм не уходит за край поля, не встаёт на сторону, занятую другим
//! штормом, и за одну фазу обновления двигается не больше раза.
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

    /// Диагональ: такой ход поворачивает шторм, а не сдвигает его.
    pub fn is_diagonal(self) -> bool {
        let (dx, dy) = self.delta();
        dx != 0 && dy != 0
    }

    /// Сдвиг по осям: для стороны света в системах, для диагонали в половинах системы.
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

/// Сторона, на которую попадёт шторм после хода. `None`, если координаты уходят в минус.
/// Есть ли такая сторона на поле, проверяет [`legal_moves`].
///
/// Сторона света сдвигает шторм на систему. Диагональ поворачивает его вокруг одного из
/// концов: середина сдвигается на полсистемы по обеим осям, ориентация меняется.
pub fn shifted(border: Border, direction: Direction) -> Option<Border> {
    let (dx, dy) = direction.delta();
    let shift = |value: u8, delta: i8| value.checked_add_signed(delta);
    if direction.is_diagonal() {
        // Вертикальная сторона (x, y) идёт от угла (x, y) до угла (x, y + 1),
        // горизонтальная — от угла (x, y) до угла (x + 1, y).
        return Some(match border {
            Border::Vertical { x, y } => Border::Horizontal {
                x: shift(x, (dx - 1) / 2)?,
                y: shift(y, (dy + 1) / 2)?,
            },
            Border::Horizontal { x, y } => Border::Vertical {
                x: shift(x, (dx + 1) / 2)?,
                y: shift(y, (dy - 1) / 2)?,
            },
        });
    }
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
    fn a_cardinal_move_keeps_orientation_and_shifts_by_one_system() {
        let vertical = Border::Vertical { x: 1, y: 0 };
        assert_eq!(
            shifted(vertical, Direction::South),
            Some(Border::Vertical { x: 1, y: 1 })
        );
        assert_eq!(
            shifted(vertical, Direction::East),
            Some(Border::Vertical { x: 2, y: 0 })
        );
        assert_eq!(shifted(vertical, Direction::North), None);
        let horizontal = Border::Horizontal { x: 0, y: 1 };
        assert_eq!(
            shifted(horizontal, Direction::North),
            Some(Border::Horizontal { x: 0, y: 0 })
        );
    }

    #[test]
    fn a_diagonal_move_turns_the_storm_onto_an_adjacent_side() {
        // Вертикальная сторона между клетками (1, 2) и (2, 2): от угла (2, 2) до (2, 3).
        let vertical = Border::Vertical { x: 2, y: 2 };
        assert_eq!(
            shifted(vertical, Direction::NorthEast),
            Some(Border::Horizontal { x: 2, y: 2 })
        );
        assert_eq!(
            shifted(vertical, Direction::NorthWest),
            Some(Border::Horizontal { x: 1, y: 2 })
        );
        assert_eq!(
            shifted(vertical, Direction::SouthEast),
            Some(Border::Horizontal { x: 2, y: 3 })
        );
        assert_eq!(
            shifted(vertical, Direction::SouthWest),
            Some(Border::Horizontal { x: 1, y: 3 })
        );
        // Горизонтальная сторона над клеткой (2, 2): от угла (2, 2) до (3, 2).
        let horizontal = Border::Horizontal { x: 2, y: 2 };
        assert_eq!(
            shifted(horizontal, Direction::NorthEast),
            Some(Border::Vertical { x: 3, y: 1 })
        );
        assert_eq!(
            shifted(horizontal, Direction::NorthWest),
            Some(Border::Vertical { x: 2, y: 1 })
        );
        assert_eq!(
            shifted(horizontal, Direction::SouthEast),
            Some(Border::Vertical { x: 3, y: 2 })
        );
        assert_eq!(
            shifted(horizontal, Direction::SouthWest),
            Some(Border::Vertical { x: 2, y: 2 })
        );
        // За край сетки шторм не поворачивается.
        assert_eq!(
            shifted(Border::Vertical { x: 0, y: 0 }, Direction::NorthWest),
            None
        );
        assert_eq!(
            shifted(Border::Horizontal { x: 0, y: 0 }, Direction::NorthEast),
            None
        );
    }

    #[test]
    fn a_turned_storm_shares_an_end_with_its_old_side() {
        let ends = |border: Border| match border {
            Border::Vertical { x, y } => [(x, y), (x, y + 1)],
            Border::Horizontal { x, y } => [(x, y), (x + 1, y)],
        };
        for border in [
            Border::Vertical { x: 3, y: 3 },
            Border::Horizontal { x: 3, y: 3 },
        ] {
            let mut turned = Vec::new();
            for direction in Direction::ALL.into_iter().filter(|d| d.is_diagonal()) {
                let to = shifted(border, direction).expect("внутри сетки");
                assert_ne!(
                    matches!(to, Border::Vertical { .. }),
                    matches!(border, Border::Vertical { .. }),
                    "поворот меняет ориентацию"
                );
                assert!(
                    ends(to).iter().any(|end| ends(border).contains(end)),
                    "{border:?} {direction:?} {to:?}"
                );
                // Обратная диагональ возвращает шторм на место.
                let (dx, dy) = direction.delta();
                let back = Direction::ALL
                    .into_iter()
                    .find(|other| other.delta() == (-dx, -dy))
                    .expect("обратное направление");
                assert_eq!(shifted(to, back), Some(border));
                turned.push(to);
            }
            turned.sort();
            turned.dedup();
            assert_eq!(turned.len(), 4, "четыре разные соседние стороны");
        }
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
