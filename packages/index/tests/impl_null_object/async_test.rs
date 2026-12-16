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
