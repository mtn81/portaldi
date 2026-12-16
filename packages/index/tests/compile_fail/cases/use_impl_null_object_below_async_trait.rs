use async_trait::async_trait;
use portaldi::*;

#[async_trait]
#[impl_null_object]
pub trait Hoge: DITarget {
    #[when_null_object(None)]
    async fn find(&self) -> Option<u32>;
}

fn main() {}
