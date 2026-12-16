use crate::helper::*;

#[derive(Debug, PartialEq)]
pub struct StoreCtx(Option<u32>);

impl StoreCtx {
    fn none() -> Self {
        StoreCtx(None)
    }
}

async fn skip_rollback(ctx: StoreCtx) -> Result<(), String> {
    assert_eq!(ctx, StoreCtx::none());
    Ok(())
}

#[impl_null_object]
#[async_trait]
pub trait StoreTransactor: DITarget {
    #[when_null_object(Ok(StoreCtx::none()))]
    async fn begin(&self) -> Result<StoreCtx, String>;

    #[when_null_object(Ok(()))]
    async fn commit(&self, ctx: StoreCtx) -> Result<(), String>;

    #[when_null_object(skip_rollback(ctx).await)]
    async fn rollback(&self, ctx: StoreCtx) -> Result<(), String>;

    async fn enabled(&self) -> bool {
        false
    }
}

struct PgTransactor;

#[async_trait]
impl StoreTransactor for PgTransactor {
    async fn begin(&self) -> Result<StoreCtx, String> {
        Ok(StoreCtx(Some(1)))
    }
    async fn commit(&self, _ctx: StoreCtx) -> Result<(), String> {
        Ok(())
    }
    async fn rollback(&self, _ctx: StoreCtx) -> Result<(), String> {
        Err("rollback".to_string())
    }
    async fn enabled(&self) -> bool {
        true
    }
}

def_async_di_provider!(dyn StoreTransactor by null_object);

#[tokio::test]
async fn test_null_object() {
    let tx = StoreTransactorProvider::di_on(&DIContainer::new()).await;
    let ctx = tx.begin().await.unwrap();
    assert_eq!(ctx, StoreCtx::none());
    assert_eq!(tx.commit(StoreCtx::none()).await, Ok(()));
    assert_eq!(tx.rollback(StoreCtx::none()).await, Ok(()));
    assert!(!tx.enabled().await);
}

#[tokio::test]
async fn test_delegates() {
    let tx: DI<dyn StoreTransactor> = DI::new(PgTransactor);
    assert_eq!(tx.begin().await, Ok(StoreCtx(Some(1))));
    assert_eq!(
        tx.rollback(StoreCtx::none()).await,
        Err("rollback".to_string())
    );
    assert!(tx.enabled().await);

    let tx = Some(PgTransactor);
    assert_eq!(tx.begin().await, Ok(StoreCtx(Some(1))));
    assert!(tx.enabled().await);
}

// A trait with native async methods can not be `dyn`, but works with concrete types.
#[impl_null_object]
trait NativeStore: DITarget {
    #[when_null_object(None)]
    async fn find(&self) -> Option<u32>;
}

struct MemNativeStore;

impl NativeStore for MemNativeStore {
    async fn find(&self) -> Option<u32> {
        Some(1)
    }
}

#[tokio::test]
async fn test_native_async() {
    assert_eq!(None::<MemNativeStore>.find().await, None);
    assert_eq!(Some(MemNativeStore).find().await, Some(1));
    assert_eq!(DI::new(MemNativeStore).find().await, Some(1));
}

// The async-trait attribute is found by the last path segment, or inside `cfg_attr`.
#[impl_null_object]
#[async_trait::async_trait]
pub trait PathNotifier: DITarget {
    #[when_null_object(None)]
    async fn notify(&self) -> Option<u32>;
}

def_async_di_provider!(dyn PathNotifier by null_object);

#[impl_null_object]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait CfgAttrNotifier: DITarget {
    #[when_null_object(None)]
    async fn notify(&self) -> Option<u32>;
}

def_async_di_provider!(dyn CfgAttrNotifier by null_object);

#[tokio::test]
async fn test_async_trait_attr_forms() {
    let c = &DIContainer::new();
    assert_eq!(PathNotifierProvider::di_on(c).await.notify().await, None);
    assert_eq!(CfgAttrNotifierProvider::di_on(c).await.notify().await, None);
}

// Placed below #[async_trait], as another macro that adds #[async_trait] would do:
// the methods have been rewritten to return `Pin<Box<dyn Future>>` when #[impl_null_object] sees them.
#[async_trait]
#[impl_null_object]
pub trait RewrittenStore: DITarget {
    #[when_null_object(Ok(()))]
    async fn save(&self, key: String) -> Result<(), String>;

    #[when_null_object(skip_rollback(StoreCtx::none()).await.map(|_| format!("none:{key}")))]
    async fn describe(&self, key: String) -> Result<String, String>;

    async fn sum(&self, (a, b): (u32, u32)) -> u32 {
        a + b
    }

    #[when_null_object(0)]
    async fn bump(&mut self) -> u32 {
        100
    }

    async fn into_count(self) -> u32
    where
        Self: Sized,
    {
        1
    }

    #[when_null_object(None)]
    fn sync_find(&self) -> Option<u32>;
}

struct MemRewrittenStore;

#[async_trait]
impl RewrittenStore for MemRewrittenStore {
    async fn save(&self, _key: String) -> Result<(), String> {
        Err("saved".to_string())
    }
    async fn describe(&self, key: String) -> Result<String, String> {
        Ok(format!("mem:{key}"))
    }
    async fn sum(&self, (a, b): (u32, u32)) -> u32 {
        a * b
    }
    async fn bump(&mut self) -> u32 {
        5
    }
    async fn into_count(self) -> u32 {
        5
    }
    fn sync_find(&self) -> Option<u32> {
        Some(1)
    }
}

def_async_di_provider!(dyn RewrittenStore by null_object);

#[tokio::test]
async fn test_below_async_trait() {
    let store = RewrittenStoreProvider::di_on(&DIContainer::new()).await;
    assert_eq!(store.save("k".to_string()).await, Ok(()));
    assert_eq!(
        store.describe("k".to_string()).await,
        Ok("none:k".to_string())
    );
    assert_eq!(store.sum((2, 3)).await, 5);
    assert_eq!(store.sync_find(), None);

    let store: DI<dyn RewrittenStore> = DI::new(MemRewrittenStore);
    assert_eq!(store.save("k".to_string()).await, Err("saved".to_string()));
    assert_eq!(
        store.describe("k".to_string()).await,
        Ok("mem:k".to_string())
    );
    assert_eq!(store.sum((2, 3)).await, 6);
    assert_eq!(store.sync_find(), Some(1));

    let mut store = Some(MemRewrittenStore);
    assert_eq!(store.bump().await, 5);
    assert_eq!(store.into_count().await, 5);
    let mut store = None::<MemRewrittenStore>;
    assert_eq!(store.bump().await, 0);
    assert_eq!(store.into_count().await, 1);
}

#[async_trait(?Send)]
#[impl_null_object]
pub trait RewrittenLocal: DITarget {
    #[when_null_object(None)]
    async fn find(&self) -> Option<u32>;
}

#[tokio::test]
async fn test_below_async_trait_not_send() {
    assert_eq!(None::<DI<dyn RewrittenLocal>>.find().await, None);
}
