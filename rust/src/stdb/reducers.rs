use godot::prelude::*;
use std::sync::mpsc::Sender;

#[derive(Clone, Copy)]
pub enum ReducerArgKind {
    String,
    U64,
    Vec3,
    F64,
}

impl ReducerArgKind {
    pub fn label(self) -> &'static str {
        match self {
            ReducerArgKind::String => "String",
            ReducerArgKind::U64 => "int",
            ReducerArgKind::Vec3 => "Vector3",
            ReducerArgKind::F64 => "f64",
        }
    }
}

#[derive(Clone, Copy)]
pub struct ReducerArgSpec {
    pub name: &'static str,
    pub kind: ReducerArgKind,
}

pub const fn arg(name: &'static str, kind: ReducerArgKind) -> ReducerArgSpec {
    ReducerArgSpec { name, kind }
}

pub fn format_arg_list(args: &[ReducerArgSpec]) -> String {
    args.iter()
        .map(|spec| format!("{}: {}", spec.name, spec.kind.label()))
        .collect::<Vec<_>>()
        .join(", ")
}

pub struct ArgCursor<'a> {
    reducer_name: &'a str,
    args: &'a Array<Variant>,
    index: usize,
}

pub type ReducerInvokeFn<C, E> = fn(&C, Sender<E>, &Array<Variant>) -> Result<(), String>;

pub struct ReducerEntry<C, E> {
    pub name: &'static str,
    pub args: &'static [ReducerArgSpec],
    pub invoke: ReducerInvokeFn<C, E>,
}

pub fn reducer_entry<'a, C, E>(
    registry: &'a [ReducerEntry<C, E>],
    name: &str,
) -> Option<&'a ReducerEntry<C, E>> {
    registry.iter().find(|entry| entry.name == name)
}

#[macro_export]
macro_rules! stdb_parse_reducer_arg {
    ($cur:expr, $name:expr, String) => {
        $cur.next_string($name)?.to_string()
    };
    ($cur:expr, $name:expr, U64) => {
        $cur.next_u64($name)?
    };
    ($cur:expr, $name:expr, Vec3) => {
        $cur.next_vec3($name)?
    };
    ($cur:expr, $name:expr, F64) => {
        $cur.next_f64($name)?
    };
}

#[macro_export]
macro_rules! stdb_define_reducers {
    (
        registry: $registry_name:ident,
        ctx: $ctx_ty:ty,
        event: $event_ty:ty,
        emit: $emit_fn:path,
        parse: $parse_macro:ident,
        convert: $convert_macro:ident,
        [ $( $name:ident ( $( $arg_name:ident : $arg_kind:ident ),* $(,)? ) ),* $(,)? ]
    ) => {
        const $registry_name: &[$crate::stdb::reducers::ReducerEntry<$ctx_ty, $event_ty>] = &[
            $(
                $crate::stdb::reducers::ReducerEntry {
                    name: stringify!($name),
                    args: &[ $( $crate::stdb::reducers::arg(stringify!($arg_name), $crate::stdb::reducers::ReducerArgKind::$arg_kind) ),* ],
                    invoke: {
                        #[allow(unused_mut)]
                        fn invoker(
                            ctx: &$ctx_ty,
                            tx: std::sync::mpsc::Sender<$event_ty>,
                            args: &Array<Variant>,
                        ) -> Result<(), String> {
                            let mut cur = $crate::stdb::reducers::ArgCursor::new(stringify!($name), args);
                            cur.expect_len({
                                let a: &[&str] = &[ $( stringify!($arg_name) ),* ];
                                a.len()
                            })?;
                            $( let $arg_name = $parse_macro!(cur, stringify!($arg_name), $arg_kind); )*
                            let tx = tx.clone();
                            paste::paste! {
                                ctx.reducers()
                                    .[< $name _then >](
                                        $( $convert_macro!($arg_name, $arg_kind), )*
                                        move |_ctx, result| {
                                            $emit_fn(&tx, stringify!($name), result);
                                        },
                                    )
                                    .map_err(|err| format!(
                                        "Failed to invoke reducer `{}`: {err}",
                                        stringify!($name),
                                    ))
                            }
                        }
                        invoker
                    },
                },
            )*
        ];
    };
}

impl<'a> ArgCursor<'a> {
    pub fn new(reducer_name: &'a str, args: &'a Array<Variant>) -> Self {
        Self {
            reducer_name,
            args,
            index: 0,
        }
    }

    pub fn expect_len(&self, expected: usize) -> Result<(), String> {
        if self.args.len() != expected {
            return Err(format!(
                "Reducer `{}` expects {} args but got {}.",
                self.reducer_name,
                expected,
                self.args.len()
            ));
        }
        Ok(())
    }

    fn next_variant(&mut self, arg_name: &str) -> Result<Variant, String> {
        let index = self.index;
        self.index += 1;
        self.args.get(index).ok_or_else(|| {
            format!(
                "Reducer `{}` missing arg `{}` at index {}.",
                self.reducer_name, arg_name, index
            )
        })
    }

    pub fn next_string(&mut self, arg_name: &str) -> Result<GString, String> {
        let value = self.next_variant(arg_name)?;
        value.try_to::<GString>().map_err(|_| {
            format!(
                "Reducer `{}` arg `{}` must be String.",
                self.reducer_name, arg_name
            )
        })
    }

    pub fn next_u64(&mut self, arg_name: &str) -> Result<u64, String> {
        let value = self.next_variant(arg_name)?;
        let parsed = if let Ok(v) = value.try_to::<i64>() {
            v
        } else if let Ok(v) = value.try_to::<f64>() {
            v as i64
        } else {
            return Err(format!(
                "Reducer `{}` arg `{}` must be a non-negative integer.",
                self.reducer_name, arg_name
            ));
        };

        u64::try_from(parsed).map_err(|_| {
            format!(
                "Reducer `{}` arg `{}` must be a non-negative integer.",
                self.reducer_name, arg_name
            )
        })
    }

    pub fn next_vec3(&mut self, arg_name: &str) -> Result<Vector3, String> {
        let value = self.next_variant(arg_name)?;
        value.try_to::<Vector3>().map_err(|_| {
            format!(
                "Reducer `{}` arg `{}` must be Vector3.",
                self.reducer_name, arg_name
            )
        })
    }

    pub fn next_f64(&mut self, arg_name: &str) -> Result<f64, String> {
        let value = self.next_variant(arg_name)?;
        if let Ok(v) = value.try_to::<f64>() {
            return Ok(v);
        }
        if let Ok(v) = value.try_to::<i64>() {
            return Ok(v as f64);
        }
        Err(format!(
            "Reducer `{}` arg `{}` must be numeric (float/int).",
            self.reducer_name, arg_name
        ))
    }
}
