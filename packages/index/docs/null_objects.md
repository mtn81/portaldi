# Null objects

Some dependencies are optional: an application may run without a transaction
manager or a notifier. Instead of holding `Option<DI<dyn T>>` and branching
everywhere, keep the field as `DI<dyn T>` and provide a Null Object, which does
nothing, when there is no implementation.

## Providing a null object

Put [`#[impl_null_object]`](macro@crate::impl_null_object) on the trait, and
define the provider with `by null_object`:

```rust
use portaldi::*;

#[impl_null_object]
pub trait Notifier: DITarget {
    #[when_null_object(false)] // returned when it is a null object
    fn notify(&self, message: &str) -> bool;
}

def_di_provider!(dyn Notifier by null_object); // generates NotifierProvider

#[derive(DIPortal)]
struct Hoge {
    notifier: DI<dyn Notifier>, // no branching on Option
}

assert!(!Hoge::di().notifier.notify("hello"));
```

`#[impl_null_object]` generates two implementations of the trait:

* `impl<T: Notifier + ?Sized> Notifier for DI<T>`, which delegates to `T`.
* `impl<T: Notifier> Notifier for Option<T>`, which delegates to `T` on `Some`,
  and returns the value of `#[when_null_object(..)]` on `None`.

With both, `Option<DI<dyn Notifier>>` implements `Notifier`. `by null_object`
caches `None::<DI<dyn Notifier>>` in the container, keyed by
`Option<DI<dyn Notifier>>`, and coerces it to `DI<dyn Notifier>`.

* `by null_object` can only be used with `dyn`, and fails to compile unless
  `Option<DI<dyn T>>` implements the trait.
* [`def_async_di_provider!`](crate::def_async_di_provider) accepts
  `by null_object` as well.
* You can also write the two implementations by hand instead of using
  `#[impl_null_object]`.

## Switching by a condition

To switch between a real implementation and a null object by a condition,
return an `Option` of the concrete type from the `def_di_provider!` closure.
`Option<MailNotifier>` is a single concrete type that implements the trait, so
`def_di_provider_raw!` is not needed:

```rust
use portaldi::*;

#[impl_null_object]
pub trait Notifier: DITarget {
    #[when_null_object(false)]
    fn notify(&self, message: &str) -> bool;
}

struct MailNotifier {}

impl Notifier for MailNotifier {
    fn notify(&self, _message: &str) -> bool {
        true
    }
}

// Some(MailNotifier) or None
def_di_provider!(dyn Notifier, |_c| {
    std::env::var("USE_MAIL").is_ok().then(|| MailNotifier {})
});

NotifierProvider::di().notify("hello");
```

## The value of a null object

For each method, the value on `None` is decided in this order:

1. The expression of `#[when_null_object(<expr>)]`.
2. The default implementation of the method. Its `self` is the `Option<T>`, so
   the other methods it calls behave as a null object too.
3. Otherwise, it fails to compile.

The value is never guessed from the return type, even for `()` or `Ok(())`:
whether doing nothing is safe depends on the trait. Write
`#[when_null_object(Default::default())]` to use `Default` explicitly.

The expression can be any expression. In it, the arguments are available by
their names, `.await` can be used in an async method, and `self` is the
`Option<T>`. Use a block or a function to do something, such as logging:

```rust
use portaldi::*;

#[impl_null_object]
pub trait Store: DITarget {
    #[when_null_object({
        println!("no store; {key} is not saved");
        Ok(())
    })]
    fn save(&self, key: &str, value: String) -> Result<(), String>;

    #[when_null_object(None)]
    fn find(&self, key: &str) -> Option<String>;

    // On None, the default implementation runs, and `self.find` returns None.
    fn exists(&self, key: &str) -> bool {
        self.find(key).is_some()
    }
}
```

On `Some` and through `DI<T>`, a method is delegated to `T` (see below for the
exceptions), so an implementation that overrides a default method (such as
`exists` above) is used.

## Async traits

`#[impl_null_object]` can be placed either above or below `#[async_trait]`.

* Above: it sees the `async fn`s, and copies the `#[async_trait]` attribute of
  the trait, including `?Send`, to the generated implementations.
* Below: it sees the methods already rewritten by async-trait, which return
  `Pin<Box<dyn Future>>`, and generates the implementations in that form. So it
  also works with another attribute macro that adds `#[async_trait]` to the
  trait, if `#[impl_null_object]` is placed below that macro.

Above, the attribute is found by its name, so `#[async_trait]` imported under
another name (`use async_trait::async_trait as at;`) is not copied, and the
signatures do not match. Place `#[impl_null_object]` below it in that case.

```rust
use portaldi::*;
use async_trait::async_trait;

#[derive(Debug, PartialEq)]
pub struct TxCtx(Option<u32>);

#[impl_null_object]
#[async_trait]
pub trait Transactor: DITarget {
    #[when_null_object(Ok(TxCtx(None)))]
    async fn begin(&self) -> Result<TxCtx, String>;

    #[when_null_object(Ok(()))]
    async fn commit(&self, ctx: TxCtx) -> Result<(), String>;
}

def_async_di_provider!(dyn Transactor by null_object);

# async fn run() {
let tx = TransactorProvider::di().await;
assert_eq!(tx.begin().await, Ok(TxCtx(None)));
# }
```

A trait with native `async fn` (without `#[async_trait]`) works with
`#[impl_null_object]` too, but it can not be used as `dyn Trait`, so it can not
be provided `by null_object`.

## Methods that can not be delegated

`DI<T>` only lends `&T`, and `T` may be a `dyn Trait`. So the methods are
handled by their receiver:

| Receiver | `DI<T>` | `Option<T>` |
|---|---|---|
| `&self` | delegated | `Some`: delegated, `None`: the value of a null object |
| `&mut self`, `self` | the default implementation | `Some`: delegated, `None`: the value of a null object |
| none, or a typed `self` (`self: Box<Self>`) | the default implementation | the default implementation |

* A method that is not delegated by `DI<T>` must have a default implementation.
* A method without `self` can not tell `Some` from `None`, so
  `#[when_null_object]` on it fails to compile.

A `&self` method with a bound on `Self`, such as `where Self: Sized`, can not
be delegated to a `T` that may be unsized, and fails to compile. It compiles if
the trait itself requires `Sized` (`trait Store: DITarget + Sized`), but then
the trait can not be used as `dyn Trait`.

## Traits with an associated type

An associated type is delegated to `T` (`type Output = <T as Codec>::Output;`),
so the trait can be used as `dyn Codec<Output = String>`. Associated consts and
generic associated types are not supported, because a trait with them can not
be used as `dyn Trait`.

`def_di_provider!` can not take `dyn Codec<Output = String>` yet. Name it with a
type alias, and return the null object from the closure. `by null_object` can
not be used here, because it requires `dyn` to be written:

```rust
use portaldi::*;

#[impl_null_object]
pub trait Codec: DITarget {
    type Output;

    #[when_null_object(None)]
    fn decode(&self, input: &str) -> Option<Self::Output>;
}

pub type StringCodec = dyn Codec<Output = String>;

def_di_provider!(StringCodec, |_c| None::<DI<StringCodec>>); // generates StringCodecProvider

assert_eq!(StringCodecProvider::di().decode("a"), None);
```

## Notes

* Supertraits other than [`DITarget`](crate::DITarget) must be implemented
  for `DI<T>` and `Option<T>` by yourself.
* The default implementation runs on an `Option<T>` on `None`. If it calls a
  `&self` method whose name is also an inherent `&self` method of `Option`
  (such as `is_some` or `iter`), the inherent method is called. Use
  `Trait::method(self, ..)` there.

Next: [Async components](crate::docs::async_components)
