//! Shared core logic. One implementation, used by both the iOS and the Android UI.
//! Replace the example below with your own logic. Everything marked `#[uniffi::export]`
//! (and `#[derive(uniffi::Object / Record / Enum)]`) becomes a Swift and a Kotlin API.
use std::sync::Mutex;

uniffi::setup_scaffolding!();

/// Example free function.
#[uniffi::export]
pub fn greeting(name: String) -> String {
    format!("Hello, {name}, from Rust!")
}

/// Example stateful object. UniFFI objects are shared references, so state sits behind a Mutex.
#[derive(uniffi::Object)]
pub struct Counter {
    value: Mutex<i64>,
}

#[uniffi::export]
impl Counter {
    #[uniffi::constructor]
    pub fn new(start: i64) -> Self {
        Self { value: Mutex::new(start) }
    }

    pub fn increment(&self) {
        *self.value.lock().unwrap() += 1;
    }

    pub fn decrement(&self) {
        *self.value.lock().unwrap() -= 1;
    }

    pub fn reset(&self) {
        *self.value.lock().unwrap() = 0;
    }

    pub fn value(&self) -> i64 {
        *self.value.lock().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_counts_up_down_and_resets() {
        let c = Counter::new(5);
        c.increment();
        c.increment();
        c.decrement();
        assert_eq!(c.value(), 6);
        c.reset();
        assert_eq!(c.value(), 0);
    }

    #[test]
    fn greeting_names_the_caller() {
        assert_eq!(greeting("Ada".into()), "Hello, Ada, from Rust!");
    }
}
