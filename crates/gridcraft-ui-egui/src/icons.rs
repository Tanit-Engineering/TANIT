//! GridCraft's icon set, drawn using TANIT SVG master artwork.
//! Accent and paper colours come from the theme tokens, so icons follow light and dark mode;
//! icons placed on the sheet ([]) keep the light colours, as the sheet does.

use egui::{Color32, Painter, Rect};

use crate::theme::Tokens;

/// The glyph on a Function Library book ([]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FnGlyph {
    /// Recently Used: a star.
    Star,
    /// Financial: a stack of coins.
    Coins,
    /// Logical: a question mark.
    Question,
    /// Text: a letter.
    Letter,
    /// Date & Time: a clock face.
    Clock,
    /// Lookup & Reference: a magnifier.
    Magnifier,
    /// Math & Trig: theta.
    Theta,
    /// More Functions: three dots.
    Dots,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Paste, Cut, Copy, Brush, Bold, Italic, Underline, Strike, Borders, BorderAll, BorderNone, BorderOutside, BorderThick, Fill, FontColor, AlignTop, AlignMiddle, AlignBottom, AlignLeft, AlignCenter, AlignRight, Orientation, IndentDec, IndentInc, Wrap, Merge, Currency, Percent, Comma, DecInc, DecDec, CondFormat, FormatTable, CellStyles, Insert, Delete, Format, Sum, FillDown, Eraser, SortFilter, Find, Undo, Redo, Save, Home, More, Chevron, ChevronUp, Close, Check, Fx, Plus, Left, Right, Normal, PageLayout, PageBreak, Minus, Table, PivotTable, Chart, ChartBar, ChartLine, ChartPie, ChartScatter, Picture, Shapes, Link, Comment, Note, TextBox, WordArt, Symbol, Equation, Sparkline, Checkbox, Button, Slider, Spin, Function, Name, Trace, Calc, Filter, SortAsc, SortDesc, Duplicates, TextColumns, Validation, Group, Ungroup, Subtotal, Lock, Spell, Freeze, Zoom, Gridlines, Theme, Margins, Orient, SheetRtl, Paper, PrintArea, Script, Pen, Share, Search, Settings, Appearance, Sheet, SheetList, Book, Folder, Header, Footer, PageNumber, PageCount, Calendar, Clock, FileName, Back, NewFile, OpenFolder, Info, Print, QuickAnalysis, Macro, Record, Relative, Collapse, Expand, Play, Step, Continue, RunTo, StopSquare,
    /// A book with a coloured spine and a category glyph (Formulas › Function Library).
    FnBook(FnGlyph),
    // Extra DATA workspace icons
    ActionJournal, AdvancedFilter, AllowEditRanges, ArrangeAll, CalculateNow, CalculateSheet, CalculationOptions, CheckAccessibility, ClearFilter, ClearFormats, CommandPalette, CreateFromSelection, DataAnalysis, DecreaseFontSize, DefineName, DeleteComment, ErrorChecking, EvaluateFormula, FlashFill, ForecastSheet, GetDataFromTextOrCsv, HideDetail, HierarchyChart, Highlighter, Icons, IncreaseFontSize, InkToShape, NewComment, NewMacro, NewWindow, NextComment, OutlineSettings, PageBreaks, PenBlack, PenRed, PreviousComment, PrintTitles, ProtectWorkbook, ReapplyFilter, RemoveArrows, SelectObjects, ShowComments, ShowDetail, ShowFormulas, Slicer, Solver, Sort, StatisticChart, SwitchWindows, TraceDependents, UseInFormula, WatchWindow, WhatIfAnalysis, WorkbookStatistics, Zoom100Percent, ZoomToSelection,
}

impl Icon {
    /// Returns the SVG master name for this icon in TANIT's icon registry.
    pub fn svg_name(&self) -> &'static str {
        match self {
            Icon::Paste => "gridcraft_paste",
            Icon::Cut => "gridcraft_cut",
            Icon::Copy => "gridcraft_copy",
            Icon::Brush => "gridcraft_brush",
            Icon::Bold => "gridcraft_bold",
            Icon::Italic => "gridcraft_italic",
            Icon::Underline => "gridcraft_underline",
            Icon::Strike => "gridcraft_strike",
            Icon::Borders => "gridcraft_borders",
            Icon::BorderAll => "gridcraft_border_all",
            Icon::BorderNone => "gridcraft_border_none",
            Icon::BorderOutside => "gridcraft_border_outside",
            Icon::BorderThick => "gridcraft_border_thick",
            Icon::Fill => "gridcraft_fill",
            Icon::FontColor => "gridcraft_font_color",
            Icon::AlignTop => "gridcraft_align_top",
            Icon::AlignMiddle => "gridcraft_align_middle",
            Icon::AlignBottom => "gridcraft_align_bottom",
            Icon::AlignLeft => "gridcraft_align_left",
            Icon::AlignCenter => "gridcraft_align_center",
            Icon::AlignRight => "gridcraft_align_right",
            Icon::Orientation => "gridcraft_orientation",
            Icon::IndentDec => "gridcraft_indent_dec",
            Icon::IndentInc => "gridcraft_indent_inc",
            Icon::Wrap => "gridcraft_wrap",
            Icon::Merge => "gridcraft_merge",
            Icon::Currency => "gridcraft_currency",
            Icon::Percent => "gridcraft_percent",
            Icon::Comma => "gridcraft_comma",
            Icon::DecInc => "gridcraft_dec_inc",
            Icon::DecDec => "gridcraft_dec_dec",
            Icon::CondFormat => "gridcraft_cond_format",
            Icon::FormatTable => "gridcraft_format_table",
            Icon::CellStyles => "gridcraft_cell_styles",
            Icon::Insert => "gridcraft_insert",
            Icon::Delete => "gridcraft_delete",
            Icon::Format => "gridcraft_format",
            Icon::Sum => "gridcraft_sum",
            Icon::FillDown => "gridcraft_fill_down",
            Icon::Eraser => "gridcraft_eraser",
            Icon::SortFilter => "gridcraft_sort_filter",
            Icon::Find => "gridcraft_find",
            Icon::Undo => "gridcraft_undo",
            Icon::Redo => "gridcraft_redo",
            Icon::Save => "gridcraft_save",
            Icon::Home => "gridcraft_home",
            Icon::More => "gridcraft_more",
            Icon::Chevron => "gridcraft_chevron",
            Icon::ChevronUp => "gridcraft_chevron_up",
            Icon::Close => "gridcraft_close",
            Icon::Check => "gridcraft_check",
            Icon::Fx => "gridcraft_fx",
            Icon::Plus => "gridcraft_plus",
            Icon::Left => "gridcraft_left",
            Icon::Right => "gridcraft_right",
            Icon::Normal => "gridcraft_normal",
            Icon::PageLayout => "gridcraft_page_layout",
            Icon::PageBreak => "gridcraft_page_break",
            Icon::Minus => "gridcraft_minus",
            Icon::Table => "gridcraft_table",
            Icon::PivotTable => "gridcraft_pivot_table",
            Icon::Chart => "gridcraft_chart",
            Icon::ChartBar => "gridcraft_chart_bar",
            Icon::ChartLine => "gridcraft_chart_line",
            Icon::ChartPie => "gridcraft_chart_pie",
            Icon::ChartScatter => "gridcraft_chart_scatter",
            Icon::Picture => "gridcraft_picture",
            Icon::Shapes => "gridcraft_shapes",
            Icon::Link => "gridcraft_link",
            Icon::Comment => "gridcraft_comment",
            Icon::Note => "gridcraft_note",
            Icon::TextBox => "gridcraft_text_box",
            Icon::WordArt => "gridcraft_word_art",
            Icon::Symbol => "gridcraft_symbol",
            Icon::Equation => "gridcraft_equation",
            Icon::Sparkline => "gridcraft_sparkline",
            Icon::Checkbox => "gridcraft_checkbox",
            Icon::Button => "gridcraft_button",
            Icon::Slider => "gridcraft_slider",
            Icon::Spin => "gridcraft_spin",
            Icon::Function => "gridcraft_function",
            Icon::Name => "gridcraft_name",
            Icon::Trace => "gridcraft_trace",
            Icon::Calc => "gridcraft_calc",
            Icon::Filter => "gridcraft_filter",
            Icon::SortAsc => "gridcraft_sort_asc",
            Icon::SortDesc => "gridcraft_sort_desc",
            Icon::Duplicates => "gridcraft_duplicates",
            Icon::TextColumns => "gridcraft_text_columns",
            Icon::Validation => "gridcraft_validation",
            Icon::Group => "gridcraft_group",
            Icon::Ungroup => "gridcraft_ungroup",
            Icon::Subtotal => "gridcraft_subtotal",
            Icon::Lock => "gridcraft_lock",
            Icon::Spell => "gridcraft_spell",
            Icon::Freeze => "gridcraft_freeze",
            Icon::Zoom => "gridcraft_zoom",
            Icon::Gridlines => "gridcraft_gridlines",
            Icon::Theme => "gridcraft_theme",
            Icon::Margins => "gridcraft_margins",
            Icon::Orient => "gridcraft_orient",
            Icon::SheetRtl => "gridcraft_sheet_rtl",
            Icon::Paper => "gridcraft_paper",
            Icon::PrintArea => "gridcraft_print_area",
            Icon::Script => "gridcraft_script",
            Icon::Pen => "gridcraft_pen",
            Icon::Share => "gridcraft_share",
            Icon::Search => "gridcraft_search",
            Icon::Settings => "gridcraft_settings",
            Icon::Appearance => "gridcraft_appearance",
            Icon::Sheet => "gridcraft_sheet",
            Icon::SheetList => "gridcraft_sheet_list",
            Icon::Book => "gridcraft_book",
            Icon::Folder => "gridcraft_folder",
            Icon::Header => "gridcraft_header",
            Icon::Footer => "gridcraft_footer",
            Icon::PageNumber => "gridcraft_page_number",
            Icon::PageCount => "gridcraft_page_count",
            Icon::Calendar => "gridcraft_calendar",
            Icon::Clock => "gridcraft_clock",
            Icon::FileName => "gridcraft_file_name",
            Icon::Back => "gridcraft_back",
            Icon::NewFile => "gridcraft_new_file",
            Icon::OpenFolder => "gridcraft_open_folder",
            Icon::Info => "gridcraft_info",
            Icon::Print => "gridcraft_print",
            Icon::QuickAnalysis => "gridcraft_quick_analysis",
            Icon::Macro => "gridcraft_macro",
            Icon::Record => "gridcraft_record",
            Icon::Relative => "gridcraft_relative",
            Icon::Collapse => "gridcraft_collapse",
            Icon::Expand => "gridcraft_expand",
            Icon::Play => "gridcraft_play",
            Icon::Step => "gridcraft_step",
            Icon::Continue => "gridcraft_continue",
            Icon::RunTo => "gridcraft_run_to",
            Icon::StopSquare => "gridcraft_stop_square",
            Icon::ActionJournal => "gridcraft_action_journal",
            Icon::AdvancedFilter => "gridcraft_advanced_filter",
            Icon::AllowEditRanges => "gridcraft_allow_edit_ranges",
            Icon::ArrangeAll => "gridcraft_arrange_all",
            Icon::CalculateNow => "gridcraft_calculate_now",
            Icon::CalculateSheet => "gridcraft_calculate_sheet",
            Icon::CalculationOptions => "gridcraft_calculation_options",
            Icon::CheckAccessibility => "gridcraft_check_accessibility",
            Icon::ClearFilter => "gridcraft_clear_filter",
            Icon::ClearFormats => "gridcraft_clear_formats",
            Icon::CommandPalette => "gridcraft_command_palette",
            Icon::CreateFromSelection => "gridcraft_create_from_selection",
            Icon::DataAnalysis => "gridcraft_data_analysis",
            Icon::DecreaseFontSize => "gridcraft_decrease_font_size",
            Icon::DefineName => "gridcraft_define_name",
            Icon::DeleteComment => "gridcraft_delete_comment",
            Icon::ErrorChecking => "gridcraft_error_checking",
            Icon::EvaluateFormula => "gridcraft_evaluate_formula",
            Icon::FlashFill => "gridcraft_flash_fill",
            Icon::ForecastSheet => "gridcraft_forecast_sheet",
            Icon::GetDataFromTextOrCsv => "gridcraft_get_data_from_text_or_csv",
            Icon::HideDetail => "gridcraft_hide_detail",
            Icon::HierarchyChart => "gridcraft_hierarchy_chart",
            Icon::Highlighter => "gridcraft_highlighter",
            Icon::Icons => "gridcraft_icons",
            Icon::IncreaseFontSize => "gridcraft_increase_font_size",
            Icon::InkToShape => "gridcraft_ink_to_shape",
            Icon::NewComment => "gridcraft_new_comment",
            Icon::NewMacro => "gridcraft_new_macro",
            Icon::NewWindow => "gridcraft_new_window",
            Icon::NextComment => "gridcraft_next_comment",
            Icon::OutlineSettings => "gridcraft_outline_settings",
            Icon::PageBreaks => "gridcraft_page_breaks",
            Icon::PenBlack => "gridcraft_pen_black",
            Icon::PenRed => "gridcraft_pen_red",
            Icon::PreviousComment => "gridcraft_previous_comment",
            Icon::PrintTitles => "gridcraft_print_titles",
            Icon::ProtectWorkbook => "gridcraft_protect_workbook",
            Icon::ReapplyFilter => "gridcraft_reapply_filter",
            Icon::RemoveArrows => "gridcraft_remove_arrows",
            Icon::SelectObjects => "gridcraft_select_objects",
            Icon::ShowComments => "gridcraft_show_comments",
            Icon::ShowDetail => "gridcraft_show_detail",
            Icon::ShowFormulas => "gridcraft_show_formulas",
            Icon::Slicer => "gridcraft_slicer",
            Icon::Solver => "gridcraft_solver",
            Icon::Sort => "gridcraft_sort",
            Icon::StatisticChart => "gridcraft_statistic_chart",
            Icon::SwitchWindows => "gridcraft_switch_windows",
            Icon::TraceDependents => "gridcraft_trace_dependents",
            Icon::UseInFormula => "gridcraft_use_in_formula",
            Icon::WatchWindow => "gridcraft_watch_window",
            Icon::WhatIfAnalysis => "gridcraft_what_if_analysis",
            Icon::WorkbookStatistics => "gridcraft_workbook_statistics",
            Icon::Zoom100Percent => "gridcraft_zoom_100_percent",
            Icon::ZoomToSelection => "gridcraft_zoom_to_selection",
            Icon::FnBook(FnGlyph::Star) => "gridcraft_fn_book_star",
            Icon::FnBook(FnGlyph::Coins) => "gridcraft_fn_book_coins",
            Icon::FnBook(FnGlyph::Question) => "gridcraft_fn_book_question",
            Icon::FnBook(FnGlyph::Letter) => "gridcraft_fn_book_letter",
            Icon::FnBook(FnGlyph::Clock) => "gridcraft_fn_book_clock",
            Icon::FnBook(FnGlyph::Magnifier) => "gridcraft_fn_book_magnifier",
            Icon::FnBook(FnGlyph::Theta) => "gridcraft_fn_book_theta",
            Icon::FnBook(FnGlyph::Dots) => "gridcraft_fn_book_dots",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Palette {
    paper: Color32,
    cat: [Color32; 8],
    recording: Color32,
    accent: Option<Color32>,
}

impl Palette {
    fn of(t: &Tokens) -> Palette {
        Palette { paper: t.paper, cat: t.cat, recording: t.recording, accent: None }
    }
}

/// The code-drawn icon that stands in for a character the current fonts cannot draw ( and
///  have no bundled egui face).
pub fn fallback_for_symbol(c: char) -> Option<Icon> {
    match c {
        '✕' => Some(Icon::Close),
        '✓' => Some(Icon::Check),
        _ => None,
    }
}

/// Draws  into  (square-ish), in colour , with the current theme's palette.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, _c: Color32) {
    paint_with(p, rect, icon, _c, &Palette::of(&Tokens::get(p.ctx())));
}

/// Draws  like [], with an accent colour.
pub fn paint_accent(p: &Painter, rect: Rect, icon: Icon, c: Color32, accent: Option<Color32>) {
    paint_with(p, rect, icon, c, &Palette { accent, ..Palette::of(&Tokens::get(p.ctx())) });
}

/// Draws  on the sheet, which stays white in both themes, so with the light palette.
pub fn paint_on_sheet(p: &Painter, rect: Rect, icon: Icon, _c: Color32) {
    let name = icon.svg_name();
    tanit_ui_kit::icons::paint_on(p, rect, name, Some(false), 1.0);
}

/// Draws  into  (square-ish), in colour , with palette .
fn paint_with(p: &Painter, rect: Rect, icon: Icon, _c: Color32, pal: &Palette) {
    tanit_look::install_tables();
    let dark = p.ctx().global_style().visuals.dark_mode;
    let name = icon.svg_name();
    if let Some(accent) = pal.accent {
        tanit_ui_kit::icons::paint_tinted(p, rect, name, 1.0, accent, 0.85);
    } else {
        tanit_ui_kit::icons::paint_on(p, rect, name, Some(dark), 1.0);
    }
}

/// Icons offered by Insert › Icons, by name.
pub const LIBRARY: &[(&str, Icon)] = &[
    ("check", Icon::Check),
    ("close", Icon::Close),
    ("plus", Icon::Plus),
    ("minus", Icon::Minus),
    ("chart", Icon::Chart),
    ("line chart", Icon::ChartLine),
    ("pie chart", Icon::ChartPie),
    ("scatter", Icon::ChartScatter),
    ("table", Icon::Table),
    ("sum", Icon::Sum),
    ("filter", Icon::Filter),
    ("lock", Icon::Lock),
    ("comment", Icon::Comment),
    ("note", Icon::Note),
    ("picture", Icon::Picture),
    ("book", Icon::Book),
    ("folder", Icon::Folder),
    ("search", Icon::Search),
    ("calculator", Icon::Calc),
    ("link", Icon::Link),
    ("pen", Icon::Pen),
    ("share", Icon::Share),
    ("settings", Icon::Settings),
    ("home", Icon::Home),
    ("save", Icon::Save),
    ("theme", Icon::Theme),
    ("shapes", Icon::Shapes),
    ("text", Icon::TextBox),
    ("trace", Icon::Trace),
    ("validation", Icon::Validation),
];

pub fn from_name(name: &str) -> Option<Icon> {
    LIBRARY.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, i)| *i)
}
