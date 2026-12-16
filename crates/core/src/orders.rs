//! Жетоны приказов: виды, запас игрока и стопки на системах.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::board::SystemId;
use crate::player::Seat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderKind {
    Advance,
    Deploy,
    Dominate,
    Strategize,
}

impl OrderKind {
    pub const ALL: [OrderKind; 4] = [
        OrderKind::Advance,
        OrderKind::Deploy,
        OrderKind::Dominate,
        OrderKind::Strategize,
    ];

    /// Можно ли вместо исполнения положить жетон на колоду событий.
    /// Стратегия туда уходит всегда, поэтому выбора у неё нет.
    pub fn may_be_deferred(self) -> bool {
        self != OrderKind::Strategize
    }
}

/// Жетон приказа на поле.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderToken {
    pub owner: Seat,
    pub kind: OrderKind,
}

/// Стопки приказов по системам. Последний элемент стопки лежит сверху.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderStacks {
    stacks: BTreeMap<SystemId, Vec<OrderToken>>,
}

impl OrderStacks {
    /// Положить приказ сверху стопки. Высота стопки не ограничена.
    pub fn place(&mut self, system: SystemId, token: OrderToken) {
        self.stacks.entry(system).or_default().push(token);
    }

    pub fn stack(&self, system: SystemId) -> &[OrderToken] {
        self.stacks.get(&system).map_or(&[], Vec::as_slice)
    }

    pub fn top(&self, system: SystemId) -> Option<OrderToken> {
        self.stack(system).last().copied()
    }

    /// Снять верхний приказ стопки.
    pub fn take_top(&mut self, system: SystemId) -> Option<OrderToken> {
        let stack = self.stacks.get_mut(&system)?;
        let token = stack.pop();
        if stack.is_empty() {
            self.stacks.remove(&system);
        }
        token
    }

    /// Переложить жетон с места `index` (снизу) наверх или вниз стопки.
    pub fn shift(&mut self, system: SystemId, index: usize, top: bool) {
        let Some(stack) = self.stacks.get_mut(&system) else {
            return;
        };
        if index >= stack.len() {
            return;
        }
        let token = stack.remove(index);
        if top {
            stack.push(token);
        } else {
            stack.insert(0, token);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.stacks.is_empty()
    }

    /// Системы, где сверху лежит приказ этого игрока, по возрастанию номера.
    pub fn tops_of(&self, seat: Seat) -> Vec<SystemId> {
        self.stacks
            .iter()
            .filter(|(_, stack)| stack.last().is_some_and(|token| token.owner == seat))
            .map(|(&system, _)| system)
            .collect()
    }

    pub fn iter(&self) -> impl Iterator<Item = (SystemId, &[OrderToken])> {
        self.stacks
            .iter()
            .map(|(&system, stack)| (system, stack.as_slice()))
    }

    /// Убрать все жетоны игрока с поля. Нужно при выбывании.
    pub fn remove_all_of(&mut self, seat: Seat) -> usize {
        let mut removed = 0;
        for stack in self.stacks.values_mut() {
            let before = stack.len();
            stack.retain(|token| token.owner != seat);
            removed += before - stack.len();
        }
        self.stacks.retain(|_, stack| !stack.is_empty());
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(owner: u8, kind: OrderKind) -> OrderToken {
        OrderToken {
            owner: Seat(owner),
            kind,
        }
    }

    #[test]
    fn newest_order_lies_on_top() {
        let mut stacks = OrderStacks::default();
        stacks.place(SystemId(2), token(0, OrderKind::Advance));
        stacks.place(SystemId(2), token(1, OrderKind::Deploy));
        assert_eq!(stacks.top(SystemId(2)), Some(token(1, OrderKind::Deploy)));
        assert_eq!(stacks.tops_of(Seat(1)), [SystemId(2)]);
        assert!(stacks.tops_of(Seat(0)).is_empty());

        assert_eq!(
            stacks.take_top(SystemId(2)),
            Some(token(1, OrderKind::Deploy))
        );
        assert_eq!(stacks.tops_of(Seat(0)), [SystemId(2)]);
        stacks.take_top(SystemId(2));
        assert!(stacks.is_empty());
    }

    #[test]
    fn stacks_have_no_height_limit() {
        let mut stacks = OrderStacks::default();
        for _ in 0..12 {
            stacks.place(SystemId(0), token(0, OrderKind::Dominate));
        }
        assert_eq!(stacks.stack(SystemId(0)).len(), 12);
    }

    #[test]
    fn only_strategize_cannot_be_deferred() {
        assert!(OrderKind::Advance.may_be_deferred());
        assert!(OrderKind::Deploy.may_be_deferred());
        assert!(OrderKind::Dominate.may_be_deferred());
        assert!(!OrderKind::Strategize.may_be_deferred());
    }
}
