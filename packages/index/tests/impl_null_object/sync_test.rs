use std::cell::Cell;

use crate::helper::*;

thread_local! {
    static SKIPPED: Cell<usize> = const { Cell::new(0) };
}

#[impl_null_object]
pub trait Store: DITarget {
    #[when_null_object(None)]
    fn find(&self, id: u32) -> Option<String>;

    fn exists(&self, id: u32) -> bool {
        self.find(id).is_some()
    }

    #[when_null_object(())]
    fn save(&self, id: u32, value: String);

    #[when_null_object(Ok(vec![]))]
    fn list(&self) -> Result<Vec<String>, String>;

    #[when_null_object(format!("none:{prefix}"))]
    fn describe(&self, prefix: &str) -> String;

    #[when_null_object({
        SKIPPED.with(|s| s.set(s.get() + 1));
        false
    })]
    fn records(&self) -> bool;

    fn sum(&self, (a, b): (u32, u32)) -> u32 {
        a + b
    }

    fn kind() -> &'static str
    where
        Self: Sized,
    {
        "default"
    }

    fn reset(&mut self) {}

    // `&mut self` and `self` are delegated by `Option<T>`, but not by `DI<T>`
    #[when_null_object(0)]
    fn bump(&mut self) -> u32 {
        100
    }

    fn into_count(self) -> u32
    where
        Self: Sized,
    {
        1
    }
}

struct MemStore;

impl Store for MemStore {
    fn find(&self, id: u32) -> Option<String> {
        (id == 1).then(|| "one".to_string())
    }
    fn exists(&self, _id: u32) -> bool {
        true
    }
    fn save(&self, _id: u32, _value: String) {}
    fn list(&self) -> Result<Vec<String>, String> {
        Ok(vec!["one".to_string()])
    }
    fn describe(&self, prefix: &str) -> String {
        format!("mem:{prefix}")
    }
    fn records(&self) -> bool {
        true
    }
    fn sum(&self, (a, b): (u32, u32)) -> u32 {
        a * b
    }
    fn kind() -> &'static str {
        "mem"
    }
    fn bump(&mut self) -> u32 {
        5
    }
    fn into_count(self) -> u32 {
        5
    }
}

def_di_provider!(dyn Store by null_object);

#[test]
fn test_null_object() {
    let store = StoreProvider::di_on(&DIContainer::new());
    assert_eq!(store.find(1), None);
    assert!(!store.exists(1));
    store.save(1, "one".to_string());
    assert_eq!(store.list(), Ok(vec![]));
    assert_eq!(store.describe("x"), "none:x");
    let skipped = SKIPPED.with(|s| s.get());
    assert!(!store.records());
    assert_eq!(SKIPPED.with(|s| s.get()), skipped + 1);
    assert_eq!(store.sum((2, 3)), 5);
}

#[test]
fn test_di_delegates() {
    let store: DI<dyn Store> = DI::new(MemStore);
    assert_eq!(store.find(1), Some("one".to_string()));
    // the override is used, not the default implementation
    assert!(store.exists(2));
    assert_eq!(store.list(), Ok(vec!["one".to_string()]));
    assert_eq!(store.describe("x"), "mem:x");
    assert!(store.records());
    assert_eq!(store.sum((2, 3)), 6);
    // a method without `self` can not be delegated, so the default implementation is used
    assert_eq!(<DI<dyn Store> as Store>::kind(), "default");
}

#[test]
fn test_option_delegates_on_some() {
    let store = Some(MemStore);
    assert!(store.exists(2));
    assert_eq!(store.describe("x"), "mem:x");
    assert_eq!(store.sum((2, 3)), 6);

    let mut store = Some(MemStore);
    store.reset();
    assert_eq!(store.bump(), 5);
    assert_eq!(store.into_count(), 5);
}

#[test]
fn test_option_methods_not_delegated_by_di() {
    // None: #[when_null_object] or the default implementation
    let mut store = None::<MemStore>;
    assert_eq!(store.bump(), 0);
    assert_eq!(store.into_count(), 1);
    // a method without `self` can not tell Some from None
    assert_eq!(<Option<MemStore> as Store>::kind(), "default");

    // DI<T> can not delegate them, so the default implementation is used
    let mut store = DI::new(MemStore);
    assert_eq!(store.bump(), 100);
    assert_eq!(store.into_count(), 1);
}

#[impl_null_object]
pub trait IdGen<ID: Clone + 'static>: DITarget
where
    ID: Send + Sync,
{
    #[when_null_object(None)]
    fn generate(&self) -> Option<ID>;
}

struct SeqGen;

impl IdGen<u64> for SeqGen {
    fn generate(&self) -> Option<u64> {
        Some(1)
    }
}

def_di_provider!(dyn IdGen<u64> by null_object);

#[test]
fn test_generic_trait() {
    assert_eq!(
        IdGenu64Provider::di_on(&DIContainer::new()).generate(),
        None
    );
    let id_gen: DI<dyn IdGen<u64>> = DI::new(SeqGen);
    assert_eq!(id_gen.generate(), Some(1));
}

#[impl_null_object]
pub trait Codec: DITarget {
    type Output;

    #[when_null_object(None)]
    fn decode(&self, input: &str) -> Option<Self::Output>;
}

struct UpperCodec;

impl Codec for UpperCodec {
    type Output = String;

    fn decode(&self, input: &str) -> Option<String> {
        Some(input.to_uppercase())
    }
}

#[test]
fn test_associated_type() {
    let codec: DI<dyn Codec<Output = String>> = DI::new(UpperCodec);
    assert_eq!(codec.decode("a"), Some("A".to_string()));

    let codec: DI<dyn Codec<Output = String>> = DI::new(None::<DI<dyn Codec<Output = String>>>);
    assert_eq!(codec.decode("a"), None);
}

// `T: SizedStore` implies `T: Sized`, so a `where Self: Sized` method can be delegated too.
#[impl_null_object]
pub trait SizedStore: DITarget + Sized {
    fn name(&self) -> &'static str
    where
        Self: Sized,
    {
        "default"
    }
}

struct MemSizedStore;

impl SizedStore for MemSizedStore {
    fn name(&self) -> &'static str {
        "mem"
    }
}

#[test]
fn test_sized_trait() {
    assert_eq!(DI::new(MemSizedStore).name(), "mem");
    assert_eq!(Some(MemSizedStore).name(), "mem");
    assert_eq!(None::<MemSizedStore>.name(), "default");
}

// The generated impls must not warn about the deprecated trait and method (`#![deny(warnings)]`).
#[impl_null_object]
#[deprecated]
pub trait OldStore: DITarget {
    #[deprecated]
    #[when_null_object(None)]
    fn find(&self) -> Option<u32>;
}

#[test]
#[allow(deprecated)]
fn test_deprecated_trait() {
    let store: Option<DI<dyn OldStore>> = None;
    assert_eq!(store.find(), None);
}
