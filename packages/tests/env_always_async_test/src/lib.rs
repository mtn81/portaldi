use portaldi::*;

#[derive(DIPortal, Debug)]
pub struct Hoge {
    foo: DI<Foo>,
}

#[derive(DIPortal, Debug)]
pub struct Foo {}

#[derive(DIPortal)]
pub struct Fuga {
    notifier: DI<dyn Notifier>,
}

pub trait Notifier: DITarget {
    fn notify(&self) -> Option<&'static str>;
}

impl<T: Notifier + ?Sized> Notifier for DI<T> {
    fn notify(&self) -> Option<&'static str> {
        (**self).notify()
    }
}

impl<T: Notifier> Notifier for Option<T> {
    fn notify(&self) -> Option<&'static str> {
        self.as_ref().and_then(|t| t.notify())
    }
}

impl NullObject for dyn Notifier {
    fn null_object_in_di() -> DI<Self> {
        DI::new(Self::null_object())
    }
}

def_async_di_provider!(dyn Notifier by null_object);

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_async() {
        let hoge = Hoge::di().await;
        println!("{:?}", hoge)
    }

    #[tokio::test]
    async fn test_null_object() {
        let fuga = Fuga::di().await;
        assert_eq!(fuga.notifier.notify(), None);
    }
}
