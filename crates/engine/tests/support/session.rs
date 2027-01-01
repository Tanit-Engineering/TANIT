// The root of each engine test binary includes this file (`include!`), so its tests name these as
// `crate::session()` and so on. Every session a test makes comes from here: the commands of the
// family crates (crates/engine-*) are installed first (`tanit_engine_app::install`), and a
// command lookup before that panics.

/// [`tanit_engine::Session::default`], with every command family installed.
#[allow(dead_code)]
pub(crate) fn session() -> tanit_engine::Session {
    tanit_engine_app::install();
    tanit_engine::Session::default()
}

/// [`tanit_engine::Session::new`], with every command family installed.
#[allow(dead_code)]
pub(crate) fn session_new(doc: tanit_doc::Document) -> tanit_engine::Session {
    tanit_engine_app::install();
    tanit_engine::Session::new(doc)
}

/// [`tanit_engine::Session::opened_at`], with every command family installed.
#[allow(dead_code)]
pub(crate) fn session_opened_at(
    doc: tanit_doc::Document,
    saved: Option<&tanit_doc::SavedModel>,
    path: Option<&str>,
) -> tanit_engine::Session {
    tanit_engine_app::install();
    tanit_engine::Session::opened_at(doc, saved, path)
}
