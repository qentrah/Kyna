//! Shared runtime implementations used in the SDK and generated native programs.
#[cfg(feature = "interactive-gui")]
pub use kyna_gui::GuiSession;

macro_rules! runtime_modules {
    ($($path:literal),+) => {
        mod primitives {
            $(include!($path);)+
            #[cfg(feature="interactive")]
            include!("../../kyna-compiler/src/services_adapter.rs.in");
            #[cfg(feature="interactive")]
            include!("../../kyna-compiler/src/science_adapter.rs.in");
            #[cfg(feature="interactive-gui")]
            include!("../../kyna-compiler/src/gui_adapter.rs.in");
        }
        pub use primitives::*;
        pub const RUNTIME_SOURCE: &str = concat!($(include_str!($path),"\n"),+);
    };
}
runtime_modules!(
    "integer.rs",
    "integer_loops.rs",
    "integer_slices.rs",
    "float.rs",
    "float_rows.rs",
    "text.rs",
    "value.rs",
    "collections.rs",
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
