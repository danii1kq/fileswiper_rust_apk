use nsh_core::prelude::*;

pub mod catalog;
pub mod fixtures;
pub mod ledger;
pub mod model;
pub mod review;
pub mod store;

#[native_module("fileswiper-native")]
fn native(registry: &mut Registry) {
    registry.class::<Counter>();
}

/// Счётчик для одного экземпляра экрана.
#[class]
pub struct Counter {
    count: u32,
}

#[class]
impl Counter {
    /// Создаёт счётчик с начальным значением 0.
    pub fn new() -> Self {
        Self { count: 0 }
    }

    /// Текущее значение.
    #[getter]
    pub fn count(&self) -> u32 {
        self.count
    }

    /// Прибавляет единицу и возвращает новое значение.
    pub fn increment(&mut self) -> u32 {
        self.count = self.count.saturating_add(1);
        self.count
    }

    /// Обнуляет счётчик и возвращает 0.
    pub fn reset(&mut self) -> u32 {
        self.count = 0;
        self.count
    }
}
