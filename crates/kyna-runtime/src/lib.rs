//! Shared runtime implementations used in the SDK and generated native programs.
#[cfg(feature = "interactive-gui")]
pub use kyna_gui::GuiSession;

// The REPL compiles these modules normally. Generated programs receive the
// same modules inline, without paths back into the compiler checkout.
macro_rules! adapters {
    ($feature:literal, $source:ident, $($name:ident),+ $(; $private:ident)*) => {
        $(#[cfg(feature = $feature)] mod $private;)*
        $(
            #[cfg(feature = $feature)]
            mod $name;
            #[cfg(feature = $feature)]
            pub use $name::*;
        )+
        pub const $source: &str = concat!(
            $("mod ", stringify!($private), " {\n",
            include_str!(concat!("primitives/", stringify!($private), ".rs")), "\n}\n",)*
            $(
            "mod ", stringify!($name), " {\n",
            include_str!(concat!("primitives/", stringify!($name), ".rs")),
            "\n}\npub use ", stringify!($name), "::*;\n",
        )+);
    };
}

macro_rules! runtime_modules {
    ($($unit:ident => $file:literal;)+ $($path:literal),+) => {
        mod primitives {
            $(mod $unit { include!($file); })+
            $(include!($path);)+
            adapters!("interactive", SERVICES_SOURCE,
                formats, client, database, crypto, logging, responses, routing; conversion; dispatch);
            adapters!("interactive", SCIENCE_SOURCE, science_adapter);
            adapters!("interactive-gui", GUI_SOURCE, gui_adapter);
        }
        pub use primitives::*;
        pub const RUNTIME_SOURCE: &str = concat!(
            $("mod ", stringify!($unit), " {\n", include_str!($file), "\n}\n",)+
            $(include_str!($path),"\n"),+);
    };
}
runtime_modules!(
    text_index => "text/index.rs";
    "integer.rs",
    "integer_loops.rs",
    "integer_slices.rs",
    "float.rs",
    "float_rows.rs",
    "text.rs",
    "value.rs",
    "coercion.rs",
    "binary.rs",
    "futures.rs",
    "collections.rs",
    "array_methods.rs",
    "array_slices.rs",
    "unique.rs",
    "host.rs",
    "extra_natives.rs",
    "gc.rs",
    "callbacks.rs",
    "diagnostics.rs",
    "unwind.rs"
);

/// Integer support for emitters that only need the original integer subset.
pub const INTEGER_RUNTIME_SOURCE: &str = concat!(
    r#"fn fail(code:&str,message:&str)->!{eprintln!("{code}: {message}");std::process::exit(1)}"#,
    "\n",
    include_str!("integer.rs")
);
