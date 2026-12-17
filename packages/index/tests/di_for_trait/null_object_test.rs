use crate::helper::*;

#[test]
fn test_def_di_provider_by_null_object() {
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
async fn test_def_async_di_provider_by_null_object() {
    let c = &DIContainer::new();
    let sender1 = SenderProvider::di_on(c).await;
    let sender2 = SenderProvider::di_on(c).await;
    assert_eq!(sender1.send().await, None);
    assert!(ptr_eq(sender1.as_ref(), sender2.as_ref()));

    let fuga = Fuga::di().await;
    assert_eq!(fuga.sender.send().await, None);
}

#[test]
fn test_switch_by_option() {
    let c = &DIContainer::new();
    assert_eq!(MailerProvider::di_on(c).mail(), None);

    let c = &DIContainer::new();
    c.put_if_absent(&DI::new(UseMail));
    assert_eq!(MailerProvider::di_on(c).mail(), Some("sent"));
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
use mailer::*;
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

    impl NullObject for dyn Notifier {
        fn null_object_in_di() -> DI<Self> {
            DI::new(Self::null_object())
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

    impl<A: 'static> NullObject for dyn Label<A> {
        fn null_object_in_di() -> DI<Self> {
            DI::new(Self::null_object())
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

    impl NullObject for dyn Sender {
        fn null_object_in_di() -> DI<Self> {
            DI::new(Self::null_object())
        }
    }

    def_async_di_provider!(dyn Sender by null_object);
}

mod mailer {
    use super::*;

    pub trait Mailer: DITarget {
        fn mail(&self) -> Option<&'static str>;
    }

    impl<T: Mailer> Mailer for Option<T> {
        fn mail(&self) -> Option<&'static str> {
            self.as_ref().and_then(|t| t.mail())
        }
    }

    struct SmtpMailer {}

    impl Mailer for SmtpMailer {
        fn mail(&self) -> Option<&'static str> {
            Some("sent")
        }
    }

    pub struct UseMail;

    def_di_provider!(dyn Mailer, |c| c.get::<UseMail>().map(|_| SmtpMailer {}));
}
