use crate::helper::*;

#[impl_di_delegate]
pub trait Store: DITarget {
    fn find(&self, id: u32) -> Option<String>;

    fn exists(&self, id: u32) -> bool {
        self.find(id).is_some()
    }

    fn sum(&self, (a, b): (u32, u32)) -> u32 {
        a + b
    }

    fn kind() -> &'static str
    where
        Self: Sized,
    {
        "default"
    }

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

// Wraps the store shared through DI, as a decorator does.
struct LoggingStore<S> {
    inner: S,
}

impl<S: Store> Store for LoggingStore<S> {
    fn find(&self, id: u32) -> Option<String> {
        self.inner.find(id).map(|v| format!("logged:{v}"))
    }
    fn exists(&self, id: u32) -> bool {
        self.inner.exists(id)
    }
}

#[test]
fn test_di_delegates() {
    let store: DI<dyn Store> = DI::new(MemStore);
    assert_eq!(store.find(1), Some("one".to_string()));
    // the override is used, not the default implementation
    assert!(store.exists(2));
    assert_eq!(store.sum((2, 3)), 6);
    // not delegated, so the default implementation is used
    assert_eq!(<DI<dyn Store> as Store>::kind(), "default");
    let mut store = DI::new(MemStore);
    assert_eq!(store.bump(), 100);
    assert_eq!(store.into_count(), 1);
}

#[test]
fn test_wrapped_in_di() {
    let store = LoggingStore {
        inner: DI::new(MemStore) as DI<dyn Store>,
    };
    assert_eq!(store.find(1), Some("logged:one".to_string()));
    // the override of the inner store reaches through DI<T>
    assert!(store.exists(2));
}

#[impl_di_delegate]
pub trait IdGen<ID: Clone + 'static>: DITarget
where
    ID: Send + Sync,
{
    fn generate(&self) -> Option<ID>;
}

struct SeqGen;

impl IdGen<u64> for SeqGen {
    fn generate(&self) -> Option<u64> {
        Some(1)
    }
}

#[test]
fn test_generic_trait() {
    let id_gen: DI<dyn IdGen<u64>> = DI::new(SeqGen);
    assert_eq!(id_gen.generate(), Some(1));
}

#[impl_di_delegate]
pub trait Codec: DITarget {
    type Output;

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
}

// A trait with an associated const is not dyn compatible, but DI<T> of a concrete T works.
#[impl_di_delegate]
pub trait Named: DITarget {
    const NAME: &'static str;

    fn name(&self) -> &'static str {
        Self::NAME
    }
}

struct Foo;

impl Named for Foo {
    const NAME: &'static str = "foo";
}

#[test]
fn test_associated_const() {
    assert_eq!(<DI<Foo> as Named>::NAME, "foo");
    assert_eq!(DI::new(Foo).name(), "foo");
}

// The generated impl must not warn about the deprecated trait and method (`#![deny(warnings)]`).
#[impl_di_delegate]
#[deprecated]
pub trait OldStore: DITarget {
    #[deprecated]
    fn find(&self) -> Option<u32>;
}

#[allow(deprecated)]
struct OldMemStore;

#[allow(deprecated)]
impl OldStore for OldMemStore {
    fn find(&self) -> Option<u32> {
        Some(1)
    }
}

#[test]
#[allow(deprecated)]
fn test_deprecated_trait() {
    let store: DI<dyn OldStore> = DI::new(OldMemStore);
    assert_eq!(store.find(), Some(1));
}
