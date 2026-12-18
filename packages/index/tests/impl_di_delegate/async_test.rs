use crate::helper::*;

#[impl_di_delegate]
#[async_trait]
pub trait EventStore: DITarget {
    async fn add(&self, events: &[u32]) -> Result<(), String>;

    async fn purge(&self) -> Result<u64, String> {
        Err("not supported".to_string())
    }
}

struct MemEventStore;

#[async_trait]
impl EventStore for MemEventStore {
    async fn add(&self, _events: &[u32]) -> Result<(), String> {
        Ok(())
    }
    async fn purge(&self) -> Result<u64, String> {
        Ok(3)
    }
}

#[tokio::test]
async fn test_delegates() {
    let store: DI<dyn EventStore> = DI::new(MemEventStore);
    assert_eq!(store.add(&[1]).await, Ok(()));
    // the override is used, not the default implementation
    assert_eq!(store.purge().await, Ok(3));
}

// Placed below #[async_trait], as another macro that adds #[async_trait] would do.
#[async_trait]
#[impl_di_delegate]
pub trait RewrittenStore: DITarget {
    async fn save(&self, key: String) -> Result<String, String>;

    async fn sum(&self, (a, b): (u32, u32)) -> u32 {
        a + b
    }
}

struct MemRewrittenStore;

#[async_trait]
impl RewrittenStore for MemRewrittenStore {
    async fn save(&self, key: String) -> Result<String, String> {
        Ok(key)
    }
    async fn sum(&self, (a, b): (u32, u32)) -> u32 {
        a * b
    }
}

#[tokio::test]
async fn test_below_async_trait() {
    let store: DI<dyn RewrittenStore> = DI::new(MemRewrittenStore);
    assert_eq!(store.save("a".to_string()).await, Ok("a".to_string()));
    assert_eq!(store.sum((2, 3)).await, 6);
}
