use crate::helper::*;

#[test]
fn test_def_di_provider_with_null_object() {
    let c = &DIContainer::new();
    let notifier1 = NotifierProvider::di_on(c);
    let notifier2 = NotifierProvider::di_on(c);
    assert_eq!(notifier1.notify(), None);
    assert!(ptr_eq(notifier1.as_ref(), notifier2.as_ref()));
    assert!(c.get::<Option<DI<dyn Notifier>>>().is_some());

    assert_eq!(LabelStringProvider::di_on(c).label(), None);

    let hoge = Hoge::di();
    assert_eq!(hoge.notifier.notify(), None);
}

#[tokio::test]
async fn test_def_async_di_provider_with_null_object() {
    let c = &DIContainer::new();
    let sender1 = SenderProvider::di_on(c).await;
    let sender2 = SenderProvider::di_on(c).await;
    assert_eq!(sender1.send().await, None);
    assert!(ptr_eq(sender1.as_ref(), sender2.as_ref()));

    let fuga = Fuga::di().await;
    assert_eq!(fuga.sender.send().await, None);
}

#[derive(DIPortal)]
struct Hoge {
    notifier: DI<dyn Notifier>,
}

#[derive(DIPortal)]
struct Fuga {
    #[inject(async)]
    sender: DI<dyn Sender>,
}

use label::*;
use notifier::*;
use sender::*;

mod notifier {
    use super::*;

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

    def_di_provider!(dyn Notifier by null_object);
}

mod label {
    use super::*;

    pub trait Label<A>: DITarget {
        fn label(&self) -> Option<A>;
    }

    impl<A, T: Label<A> + ?Sized> Label<A> for DI<T> {
        fn label(&self) -> Option<A> {
            (**self).label()
        }
    }

    impl<A, T: Label<A>> Label<A> for Option<T> {
        fn label(&self) -> Option<A> {
            self.as_ref().and_then(|t| t.label())
        }
    }

    def_di_provider!(dyn Label<String> by null_object);
}

mod sender {
    use super::*;

    #[async_trait]
    pub trait Sender: DITarget {
        async fn send(&self) -> Option<&'static str>;
    }

    #[async_trait]
    impl<T: Sender + ?Sized> Sender for DI<T> {
        async fn send(&self) -> Option<&'static str> {
            (**self).send().await
        }
    }

    #[async_trait]
    impl<T: Sender> Sender for Option<T> {
        async fn send(&self) -> Option<&'static str> {
            match self {
                Some(t) => t.send().await,
                None => None,
            }
        }
    }

    def_async_di_provider!(dyn Sender by null_object);
}
