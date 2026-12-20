//! Shared runtime implementations used in the SDK and generated native programs.
#[cfg(feature = "interactive-gui")]
pub use kyna_gui::GuiSession;

macro_rules! runtime_modules {
    ($($path:literal),+) => {
        mod primitives {
            $(include!($path);)+
            #[cfg(feature="interactive")]
            const SERVICE_ENTRY: Option<fn()> = None;
            #[cfg(feature="interactive")]
            include!("adapters/json.rs.in");
            #[cfg(feature="interactive")]
            include!("adapters/services.rs.in");
            #[cfg(feature="interactive")]
            fn direct_http_body(_: usize, _: &mut kyna_services::server::Incoming) -> Option<ServiceBody> {
                None
            }
            #[cfg(feature="interactive")]
            include!("adapters/science.rs.in");
            #[cfg(feature="interactive-gui")]
            include!("adapters/gui.rs.in");
        }
        pub use primitives::*;
        pub const RUNTIME_SOURCE: &str = concat!($(include_str!($path),"\n"),+);
    };
}
runtime_modules!(
    "integer.rs",
    "float.rs",
    "text.rs",
    "value.rs",
    "binary.rs",
    "futures.rs",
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

pub const SERVICES_ADAPTER_SOURCE: &str = concat!(
    include_str!("adapters/json.rs.in"),
    "\n",
    include_str!("adapters/services.rs.in")
);

pub const SCIENCE_ADAPTER_SOURCE: &str = include_str!("adapters/science.rs.in");

pub const GUI_ADAPTER_SOURCE: &str = include_str!("adapters/gui.rs.in");
