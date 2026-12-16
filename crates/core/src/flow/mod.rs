//! Ход партии: раунд, его фазы и общие шаги после приказа.

pub(crate) mod capacity;
pub(crate) mod events;
pub(crate) mod operations;
pub(crate) mod planning;
pub(crate) mod refresh;
pub(crate) mod round;

pub use planning::order_systems;
