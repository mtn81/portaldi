use crate::helper::*;

#[impl_null_object]
pub trait Notifier: DITarget {
    #[when_null_object(None)]
    fn notify(&self) -> Option<&'static str>;
}

struct MailNotifier;

impl Notifier for MailNotifier {
    fn notify(&self) -> Option<&'static str> {
        Some("mail")
    }
}

struct Hoge {
    notifier: DI<dyn Notifier>,
}

fn notify_with<N: Notifier>(notifier: N) -> Option<&'static str> {
    notifier.notify()
}

#[test]
fn test_di_null_object() {
    let hoge = Hoge {
        notifier: DI::null_object(),
    };
    assert_eq!(hoge.notifier.notify(), None);

    let notifier = DI::<dyn Notifier>::null_object();
    assert_eq!(notifier.notify(), None);
}

#[test]
fn test_option_null_object() {
    let notifier = <dyn Notifier>::null_object();
    assert!(notifier.is_none());
    assert_eq!(notify_with(notifier), None);
    assert_eq!(notify_with(MailNotifier), Some("mail"));
}

#[test]
fn test_switch_by_option() {
    let pick = |enabled: bool| -> DI<dyn Notifier> {
        if enabled {
            DI::new(MailNotifier)
        } else {
            DI::null_object()
        }
    };
    assert_eq!(pick(true).notify(), Some("mail"));
    assert_eq!(pick(false).notify(), None);
}

#[test]
fn test_provider_keeps_the_key() {
    def_di_provider!(dyn Notifier by null_object);

    let c = &DIContainer::new();
    assert_eq!(NotifierProvider::di_on(c).notify(), None);
    assert!(c.get::<Option<DI<dyn Notifier>>>().is_some());
}

#[impl_null_object]
#[async_trait]
pub trait Sender: DITarget {
    #[when_null_object(None)]
    async fn send(&self) -> Option<u32>;
}

#[tokio::test]
async fn test_async_trait() {
    let sender: DI<dyn Sender> = DI::null_object();
    assert_eq!(sender.send().await, None);
}

#[impl_null_object]
pub trait IdGen<ID>: DITarget {
    #[when_null_object(None)]
    fn generate(&self) -> Option<ID>;
}

#[test]
fn test_generic_trait() {
    let id_gen: DI<dyn IdGen<u64>> = DI::null_object();
    assert_eq!(id_gen.generate(), None);
    assert!(<dyn IdGen<String>>::null_object().is_none());
}

#[impl_null_object]
pub trait Buffer<T, const N: usize>: DITarget {
    #[when_null_object(None)]
    fn fill(&self, value: T) -> Option<[T; N]>;
}

struct CopyBuffer;

impl<const N: usize> Buffer<u8, N> for CopyBuffer {
    fn fill(&self, value: u8) -> Option<[u8; N]> {
        Some([value; N])
    }
}

#[test]
fn test_const_generic_trait() {
    let buffer: DI<dyn Buffer<u8, 2>> = DI::null_object();
    assert_eq!(buffer.fill(1), None);
    assert!(<dyn Buffer<String, 3>>::null_object().is_none());

    let buffer: DI<dyn Buffer<u8, 2>> = DI::new(CopyBuffer);
    assert_eq!(buffer.fill(1), Some([1, 1]));
}

#[impl_null_object]
pub trait Codec: DITarget {
    type Output: Clone;

    #[when_null_object(None)]
    fn decode(&self, input: &str) -> Option<Self::Output>;
}

#[test]
fn test_associated_type() {
    let codec: DI<dyn Codec<Output = String>> = DI::null_object();
    assert_eq!(codec.decode("a"), None);
}

// A method with `where Self: Sized` is not part of the trait object.
#[impl_null_object]
pub trait SizedMethodStore: DITarget {
    fn kind() -> &'static str
    where
        Self: Sized,
    {
        "default"
    }

    #[when_null_object(None)]
    fn find(&self) -> Option<u32>;
}

#[test]
fn test_sized_methods_keep_dyn_compatible() {
    let store: DI<dyn SizedMethodStore> = DI::null_object();
    assert_eq!(store.find(), None);
    assert_eq!(<Option<DI<dyn SizedMethodStore>>>::kind(), "default");
}
