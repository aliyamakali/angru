mod langs_a;
mod langs_b;
mod langs_c;

use windows::Win32::Globalization::GetUserDefaultUILanguage;

use crate::model::SystemShortcutKind;

#[derive(Debug, Clone, Copy)]
pub struct LanguageMeta {
    pub code: &'static str,
    pub native_name: &'static str,
    pub strings: &'static Strings,
}

#[derive(Debug, Clone, Copy)]
pub struct Strings {
    pub search_placeholder: &'static str,
    pub empty_drop_hint: &'static str,
    pub empty_desktop_hint: &'static str,
    pub no_results: &'static str,
    pub sort_manual: &'static str,
    pub sort_mru: &'static str,
    pub sort_grouped: &'static str,
    pub sort_alpha: &'static str,
    pub tab_general: &'static str,
    pub tab_desktop: &'static str,
    pub tab_start_menu: &'static str,
    pub tab_new: &'static str,
    pub tab_rename: &'static str,
    pub tab_delete: &'static str,
    pub ctx_toggle_search: &'static str,
    pub group_pinned: &'static str,
    pub group_apps: &'static str,
    pub group_folders: &'static str,
    pub group_other: &'static str,
    pub ctx_open: &'static str,
    pub ctx_open_location: &'static str,
    pub ctx_save_to_desktop: &'static str,
    pub ctx_save_to_folder: &'static str,
    pub err_shortcut_failed: &'static str,
    pub ctx_edit: &'static str,
    pub ctx_set_emoji: &'static str,
    pub ctx_pick_icon: &'static str,
    pub ctx_reset_icon: &'static str,
    pub ctx_move_to_tab: &'static str,
    pub ctx_delete: &'static str,
    pub ctx_add_installed: &'static str,
    pub ctx_add_folder: &'static str,
    pub ctx_add_file: &'static str,
    pub ctx_add_manual: &'static str,
    pub ctx_import_start_menu: &'static str,
    pub ctx_pin_item: &'static str,
    pub ctx_unpin_item: &'static str,
    #[allow(dead_code)]
    pub ctx_new_group: &'static str,
    #[allow(dead_code)]
    pub ctx_create_taskbar_shortcut: &'static str,
    #[allow(dead_code)]
    pub ctx_open_shortcuts_folder: &'static str,
    pub ctx_refresh: &'static str,
    pub settings_title: &'static str,
    pub lbl_language: &'static str,
    pub lbl_lang_auto: &'static str,
    pub lbl_theme: &'static str,
    pub theme_auto: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub lbl_default_sort: &'static str,
    pub lbl_tile_size: &'static str,
    pub tile_compact: &'static str,
    pub tile_normal: &'static str,
    pub tile_large: &'static str,
    pub chk_close_on_launch: &'static str,
    pub chk_show_desktop_tab: &'static str,
    pub chk_desktop_show_all: &'static str,
    pub chk_show_start_menu_tab: &'static str,
    pub chk_dynamic_group_icon: &'static str,
    pub lbl_system_shortcuts: &'static str,
    pub sys_this_pc: &'static str,
    pub sys_documents: &'static str,
    pub sys_network: &'static str,
    pub sys_recycle_bin: &'static str,
    pub sys_downloads: &'static str,
    pub sys_control_panel: &'static str,
    pub lbl_groups: &'static str,
    pub btn_new_group: &'static str,
    pub btn_create_shortcut: &'static str,
    pub btn_open_shortcuts: &'static str,
    pub btn_add: &'static str,
    pub btn_save: &'static str,
    pub btn_cancel: &'static str,
    pub btn_browse: &'static str,
    pub btn_browse_folder: &'static str,
    pub edit_title: &'static str,
    pub create_title: &'static str,
    pub installed_apps_title: &'static str,
    pub lbl_name: &'static str,
    pub lbl_target: &'static str,
    pub target_hint: &'static str,
    pub lbl_arguments: &'static str,
    pub lbl_subgroup: &'static str,
    pub lbl_icon_mode: &'static str,
    pub icon_auto: &'static str,
    pub icon_custom: &'static str,
    pub icon_emoji: &'static str,
    pub lbl_emoji_optional: &'static str,
    pub shortcut_created_msg: &'static str,
    pub err_save_failed: &'static str,
    pub err_load_failed: &'static str,
    pub chk_check_updates: &'static str,
    pub btn_check_now: &'static str,
    pub update_available: &'static str,
    pub update_confirm: &'static str,
    pub update_installing: &'static str,
    pub update_done: &'static str,
    pub update_none: &'static str,
    pub err_update_check: &'static str,
    pub err_update_install: &'static str,
    pub err_update_access: &'static str,
    pub err_update_verify: &'static str,
    pub items_count_label: &'static str,
    pub tooltip_add: &'static str,
    pub tooltip_pin: &'static str,
    pub tooltip_settings: &'static str,
    #[allow(dead_code)]
    pub tooltip_group_switch: &'static str,
    pub view_grid: &'static str,
    pub view_list: &'static str,
    pub chk_show_own_tabs: &'static str,
    pub lbl_sections: &'static str,
    pub sections_note: &'static str,
    pub sections_keep_one: &'static str,
    pub ctx_hide_tab: &'static str,
    /// `{name}` is replaced.
    pub confirm_tab_hide: &'static str,
    pub ask_show_own_tabs: &'static str,
    /// `{name}` and `{count}` are replaced.
    pub confirm_tab_delete: &'static str,
    pub btn_hide: &'static str,
    pub btn_rename: &'static str,
    pub btn_delete: &'static str,
    pub delete_last_tab: &'static str,
    pub emoji_title: &'static str,
    pub emoji_none: &'static str,
    pub emoji_more_hint: &'static str,
}

impl Strings {
    pub fn system_shortcut_label(&self, kind: SystemShortcutKind) -> &'static str {
        match kind {
            SystemShortcutKind::ThisPc => self.sys_this_pc,
            SystemShortcutKind::Documents => self.sys_documents,
            SystemShortcutKind::Network => self.sys_network,
            SystemShortcutKind::RecycleBin => self.sys_recycle_bin,
            SystemShortcutKind::Downloads => self.sys_downloads,
            SystemShortcutKind::ControlPanel => self.sys_control_panel,
        }
    }
}

pub static LANGUAGES: &[LanguageMeta] = &[
    LanguageMeta { code: "tr", native_name: "Türkçe", strings: &langs_a::TR },
    LanguageMeta { code: "en", native_name: "English", strings: &langs_a::EN },
    LanguageMeta { code: "de", native_name: "Deutsch", strings: &langs_a::DE },
    LanguageMeta { code: "fr", native_name: "Français", strings: &langs_a::FR },
    LanguageMeta { code: "es", native_name: "Español", strings: &langs_a::ES },
    LanguageMeta { code: "pt", native_name: "Português", strings: &langs_a::PT },
    LanguageMeta { code: "it", native_name: "Italiano", strings: &langs_a::IT },
    LanguageMeta { code: "nl", native_name: "Nederlands", strings: &langs_a::NL },
    LanguageMeta { code: "pl", native_name: "Polski", strings: &langs_b::PL },
    LanguageMeta { code: "ru", native_name: "Русский", strings: &langs_b::RU },
    LanguageMeta { code: "uk", native_name: "Українська", strings: &langs_b::UK },
    LanguageMeta { code: "ja", native_name: "日本語", strings: &langs_b::JA },
    LanguageMeta { code: "ko", native_name: "한국어", strings: &langs_b::KO },
    LanguageMeta { code: "zh", native_name: "简体中文", strings: &langs_b::ZH },
    LanguageMeta { code: "hi", native_name: "हिन्दी", strings: &langs_b::HI },
    LanguageMeta { code: "id", native_name: "Bahasa Indonesia", strings: &langs_b::ID },
    LanguageMeta { code: "ar", native_name: "العربية", strings: &langs_c::AR },
    LanguageMeta { code: "ms", native_name: "Bahasa Melayu", strings: &langs_c::MS },
    LanguageMeta { code: "ur", native_name: "اردو", strings: &langs_c::UR },
];

pub fn get_strings(lang_pref: &str) -> &'static Strings {
    let code = if lang_pref.is_empty() || lang_pref == "auto" {
        detect_system_lang()
    } else {
        lang_pref
    };
    LANGUAGES
        .iter()
        .find(|l| l.code.eq_ignore_ascii_case(code))
        .map(|l| l.strings)
        .unwrap_or(&langs_a::EN)
}

pub fn detect_system_lang() -> &'static str {
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    let primary = lang_id & 0x03FF;
    match primary {
        0x1F => "tr", // Turkish
        0x09 => "en", // English
        0x07 => "de", // German
        0x0C => "fr", // French
        0x0A => "es", // Spanish
        0x16 => "pt", // Portuguese
        0x10 => "it", // Italian
        0x13 => "nl", // Dutch
        0x15 => "pl", // Polish
        0x19 => "ru", // Russian
        0x22 => "uk", // Ukrainian
        0x11 => "ja", // Japanese
        0x12 => "ko", // Korean
        0x04 => "zh", // Chinese
        0x39 => "hi", // Hindi
        0x21 => "id", // Indonesian
        0x01 => "ar", // Arabic
        0x3E => "ms", // Malay
        0x20 => "ur", // Urdu
        _ => "en",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_19_languages_registered_and_non_empty() {
        assert!(LANGUAGES.len() >= 19);
        assert_eq!(LANGUAGES.len(), 19);
        for lang in LANGUAGES {
            assert!(!lang.code.is_empty());
            assert!(!lang.native_name.is_empty());
            assert!(!lang.strings.search_placeholder.is_empty());
            assert!(!lang.strings.tab_desktop.is_empty());
            assert!(!lang.strings.settings_title.is_empty());
            assert!(!lang.strings.sys_this_pc.is_empty());
            assert!(!lang.strings.sys_recycle_bin.is_empty());
            assert!(!lang.strings.err_save_failed.is_empty());
            assert!(!lang.strings.err_load_failed.is_empty());
            assert!(!lang.strings.err_update_verify.is_empty());
            assert!(!lang.strings.sections_keep_one.is_empty());
            assert!(lang.strings.emoji_more_hint.contains("Win\u{a0}+\u{a0}."), "{}", lang.code);
            // The question and the explanation are shown separately.
            assert_eq!(lang.strings.confirm_tab_hide.split("\n\n").count(), 2, "{}", lang.code);
            assert_eq!(lang.strings.confirm_tab_delete.split("\n\n").count(), 2, "{}", lang.code);
            assert!(lang.strings.confirm_tab_hide.contains("{name}"), "{}", lang.code);
            for part in ["{name}", "{count}"] {
                assert!(lang.strings.confirm_tab_delete.contains(part), "{}", lang.code);
            }
            assert_eq!(get_strings(lang.code).settings_title, lang.strings.settings_title);
        }
        // Fallback check
        assert_eq!(get_strings("zz").settings_title, langs_a::EN.settings_title);
    }
}
