use portaldi::*;
use async_trait::async_trait;

#[derive(DIPortal, Debug)]
pub struct Hoge {
    foo: DI<Foo>,
}

#[derive(DIPortal, Debug)]
pub struct Foo {}


#[derive(DIPortal, Debug)]
pub struct AsyncHoge {
    #[inject(async)]
    foo: DI<AsyncFoo>,
}

#[derive(Debug)]
pub struct AsyncFoo {}

#[provider(Self)]
#[async_trait(?Send)]
impl AsyncDIPortal for AsyncFoo {
    async fn create_for_di(_container: &portaldi::DIContainer) -> Self {
        AsyncFoo {}
    }
}

// `?Send` is copied from the trait to the generated impls, and `DI` is `Rc` here.
#[impl_null_object]
#[async_trait(?Send)]
pub trait Notifier: DITarget {
    #[when_null_object(None)]
    async fn notify(&self) -> Option<String>;
}

// !Send, which is allowed in the single-threaded container
pub struct LocalNotifier {
    name: std::rc::Rc<String>,
}

#[async_trait(?Send)]
impl Notifier for LocalNotifier {
    async fn notify(&self) -> Option<String> {
        Some(self.name.to_string())
    }
}

def_async_di_provider!(dyn Notifier by null_object);

#[impl_di_delegate]
#[async_trait(?Send)]
pub trait Recorder: DITarget {
    async fn record(&self) -> Option<String>;
}

#[async_trait(?Send)]
impl Recorder for LocalNotifier {
    async fn record(&self) -> Option<String> {
        Some(self.name.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sync() {
        let hoge = Hoge::di();
        println!("{:?}", hoge);
        assert_eq!(global::get::<Hoge>().is_some(), true);
    }
    #[test]
    fn test_sync_2() {
        let c = DIContainer::new();
        let hoge = Hoge::di_on(&c);
        println!("{:?}", hoge)
    }

    #[tokio::test]
    async fn test_async() {
        let hoge = AsyncHoge::di().await;
        println!("{:?}", hoge)
    }
    #[tokio::test]
    async fn test_async_2() {
        let c = DIContainer::new();
        let hoge = AsyncHoge::di_on(&c).await;
        println!("{:?}", hoge)
    }

    #[tokio::test]
    async fn test_impl_null_object() {
        let notifier = NotifierProvider::di_on(&DIContainer::new()).await;
        assert_eq!(notifier.notify().await, None);

        let notifier: DI<dyn Notifier> = DI::new(LocalNotifier {
            name: std::rc::Rc::new("local".to_string()),
        });
        assert_eq!(notifier.notify().await, Some("local".to_string()));

        let notifier: DI<dyn Notifier> = DI::null_object();
        assert_eq!(notifier.notify().await, None);
    }

    #[tokio::test]
    async fn test_impl_di_delegate() {
        let recorder: DI<dyn Recorder> = DI::new(LocalNotifier {
            name: std::rc::Rc::new("local".to_string()),
        });
        assert_eq!(recorder.record().await, Some("local".to_string()));
    }
}
