use super::kw;
use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::{
    Ident, Token, Type, TypePath, TypeTuple,
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
    token::Comma,
};

// syn::Generics では unit を解決できなかったので自前で実装
#[derive(Debug, Default)]
pub struct Generics_ {
    pub lt: Option<Token![<]>,
    pub params: Punctuated<Type, Comma>,
    pub gt: Option<Token![>]>,
}

impl Parse for Generics_ {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(if input.peek(Token![<]) {
            let lt: Token![<] = input.parse()?;
            let mut params: Punctuated<Type, Comma> = Punctuated::new();
            let gt: Token![>];
            loop {
                let t: Type = input.parse()?;
                params.push(t);
                if input.peek(Comma) {
                    let _: Comma = input.parse()?;
                }
                if input.peek(Token![>]) {
                    gt = input.parse()?;
                    break;
                }
            }
            Self {
                lt: Some(lt),
                params,
                gt: Some(gt),
            }
        } else {
            Self {
                lt: None,
                params: Punctuated::new(),
                gt: None,
            }
        })
    }
}

impl ToTokens for Generics_ {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.lt.to_tokens(tokens);
        self.params.to_tokens(tokens);
        self.gt.to_tokens(tokens);
    }
}

impl Generics_ {
    pub fn type_params_str(&self) -> String {
        self.params
            .iter()
            .flat_map(|p| match p {
                Type::Path(TypePath { path, .. }) => Some(path.to_token_stream().to_string()),
                Type::Tuple(TypeTuple { elems, .. }) if elems.is_empty() => {
                    Some("Unit".to_string())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
            .concat()
    }
}

#[derive(Debug)]
pub struct DefDiProviderInput {
    pub kw_dyn: Option<Token![dyn]>,
    pub target_ident: syn::Ident,
    pub generics: Generics_,
    pub source: ProviderSource,
}

#[derive(Debug)]
pub enum ProviderSource {
    /// `, |c| { .. }`
    Closure(syn::ExprClosure),
    /// `by null_object`
    NullObject(kw::null_object),
}

impl Parse for DefDiProviderInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let kw_dyn = if input.peek(Token![dyn]) {
            Some(input.parse()?)
        } else {
            None
        };
        let target_ident = input.parse()?;
        let generics = input.parse()?;
        let source = if input.peek(kw::by) {
            let _: kw::by = input.parse()?;
            ProviderSource::NullObject(input.parse()?)
        } else {
            let _: Token![,] = input.parse()?;
            ProviderSource::Closure(input.parse()?)
        };

        Ok(DefDiProviderInput {
            kw_dyn,
            target_ident,
            generics,
            source,
        })
    }
}

#[derive(Debug)]
pub struct ProvideTarget {
    pub ident: Ident,
    pub generics: Generics_,
}

impl Parse for ProvideTarget {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let ident = input.parse()?;
        let generics = input.parse()?;
        Ok(Self { ident, generics })
    }
}

pub fn abort_null_object_without_dyn(kw: kw::null_object) -> ! {
    proc_macro_error::abort!(
        kw,
        "`by null_object` can only be used for a trait object";
        help = "add `dyn` before the target trait"
    );
}
