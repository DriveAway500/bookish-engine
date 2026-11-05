//! Pure canvas model: schema, migration, validation and semantic diff. No I/O.

mod diff;
mod migrate;
mod schema;
mod validate;

pub use diff::{diff_canvases, CanvasDiff, PieceMove};
pub use schema::{
    CanvasMeta, Connection, PieceLayout, ViewState, CURRENT_SCHEMA_VERSION, MAX_LABEL_CHARS,
};
