//! Native GPU PDF viewer ([`PdfView`]) for
//! [`Mode::Pdf`](rove_code::Mode::Pdf).
//!
//! Opens PDF documents asynchronously on background workers via `rove-pdf`,
//! renders visible pages into retained GPU fragments via `rove-pdf-gfx` with
//! LRU caching, and provides continuous multi-page scrolling, zoom & rotation,
//! document outline navigation, text selection & copy, cross-page search,
//! interactive link annotations, and encrypted PDF password unlock.

mod paint;
mod view;

pub use view::{PdfFacts, PdfHandle, PdfView, PdfZoom};
