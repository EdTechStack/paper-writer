//! Stable `AppError.detail` codes for New Project (Issue 11 §8). The UI picks
//! its step and words by these codes, never by the English message.

pub mod code {
    pub const TITLE: &str = "new-project:title";
    pub const TEMPLATE: &str = "new-project:template";
    pub const TEMPLATE_MISSING: &str = "new-project:template-missing";
    pub const TEMPLATE_FIXED_STYLE: &str = "new-project:template-fixed-style";
    pub const VARIANT: &str = "new-project:variant";
    pub const STYLE: &str = "new-project:style";
    pub const STYLE_UNKNOWN: &str = "new-project:style-unknown";
    pub const STYLE_ENGINE: &str = "new-project:style-engine";
    pub const FONT: &str = "new-project:font";
    pub const FONT_UNSUPPORTED: &str = "new-project:font-unsupported";
    pub const FONT_NOT_FOUND: &str = "new-project:font-not-found";
    pub const FONT_BAD_EXT: &str = "new-project:font-bad-extension";
    pub const FONT_NOT_FONT: &str = "new-project:font-not-a-font";
    pub const FONT_UNREADABLE: &str = "new-project:font-unreadable";
    pub const FONT_TOO_BIG: &str = "new-project:font-too-big";
    pub const FONT_VARIABLE_LATEX: &str = "new-project:font-variable-latex";
    pub const FONT_LICENCE: &str = "new-project:font-licence";
    pub const FONT_NO_FAMILY: &str = "new-project:font-no-family";
    pub const FONT_ICON: &str = "new-project:font-icon";
    pub const FONT_NO_REGULAR: &str = "new-project:font-no-regular";
    pub const SIZE: &str = "new-project:size";
    pub const SIZE_UNSUPPORTED: &str = "new-project:size-unsupported";
    pub const PARTS: &str = "new-project:parts";
    pub const PART_UNKNOWN: &str = "new-project:part-unknown";
    pub const PAGE_LIMIT: &str = "new-project:page-limit";
    pub const ABSTRACT_LANGUAGES: &str = "new-project:abstract-languages";
    pub const ABSTRACT_LANGUAGE_UNSUPPORTED: &str = "new-project:abstract-language-unsupported";
}
