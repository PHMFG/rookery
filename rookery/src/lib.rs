#![doc = include_str!("../../docs/public/rookery.md")]

#[cfg(feature = "cli")]
pub use rookery_cli as cli;
#[cfg(feature = "files")]
pub use rookery_files as files;
#[cfg(feature = "search")]
pub use rookery_indexer as indexer;
#[cfg(feature = "media")]
pub use rookery_media as media;
#[cfg(feature = "preview")]
pub use rookery_preview as preview;
#[cfg(feature = "report")]
pub use rookery_report as report;
#[cfg(feature = "search")]
pub use rookery_search as search;
#[cfg(feature = "store")]
pub use rookery_store as store;
#[cfg(feature = "ui")]
pub use rookery_tokens as tokens;
#[cfg(feature = "ui")]
pub use rookery_ui as ui;
#[cfg(feature = "update")]
pub use rookery_update as update;

#[cfg(doctest)]
#[doc = include_str!("../../docs/public/example.md")]
pub struct ExampleGuide;
