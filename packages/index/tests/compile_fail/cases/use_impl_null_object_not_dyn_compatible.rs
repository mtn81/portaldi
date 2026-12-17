use portaldi::*;

#[impl_null_object]
pub trait NativeAsync: DITarget {
    #[when_null_object(None)]
    async fn find(&self) -> Option<u32>;
}

#[impl_null_object]
pub trait SizedTrait: DITarget + Sized {
    #[when_null_object(None)]
    fn find(&self) -> Option<u32>;
}

fn main() {}
