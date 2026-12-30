#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod app_actions;
mod background;
mod bitmap_sample;
mod boot_splash;
mod bottom_terminal;
mod bottom_terminal_tabs;
mod chat;
mod chat_actions;
mod chat_events;
mod chat_pool;
mod chat_sleep;
mod chat_start;
mod chat_sync;
mod chat_ui;
mod clipboard_image;
mod codex_icons;
mod compose_images;
mod composer;
#[cfg(test)]
mod composer_input_tests;
mod composer_context_pills;
mod composer_menu;
mod composer_mention_list;
mod composer_mentions;
mod composer_model_list;
mod composer_picker;
mod composer_ring;
mod composer_session_refs;
mod composer_slash;
mod composer_slash_state;
mod composer_slider;
mod composer_toolbar;
mod composer_trust;
mod computer_use;
mod context_bar;
mod context_bar_popovers;
mod context_bar_project;
mod context_window;
mod crash_log;
mod dialogs;
mod form_controls;
mod history_images;
mod image_lightbox;
mod markdown;
mod markdown_blocks;
mod markdown_code;
mod markdown_fade;
mod markdown_inline;
mod markdown_link_menu;
mod markdown_media;
mod markdown_stream;
mod markdown_syntax;
#[cfg(test)]
mod markdown_tests;
mod markdown_tokens;
mod mem_trim;
mod mention_search;
mod model_form;
mod palette_actions;
mod updater;
mod projects;
mod startup;
mod history_preview;
mod protocol;
mod resume_send;
mod session_search;
mod session_views;
#[cfg(test)]
mod session_switch_real;
#[cfg(test)]
mod session_switch_smoke;
mod settings;
mod sidebar;
mod sidebar_agent;
mod sidebar_chrome;
mod sidebar_footer;
mod sidebar_icons;
mod sidebar_mascot;
mod sidebar_menu_ui;
mod sidebar_menus;
mod sidebar_resize;
mod sidebar_rows;
mod sidebar_session_menu;
mod sidebar_session_row;
mod sidebar_state;
mod sidebar_title;
mod sidebar_tree;
mod sidebar_tree_parts;
mod skin;
mod skin_custom;
mod skin_motion;
mod skin_presets;
mod skin_theme;
mod skin_tokens;
#[cfg(test)]
mod smoke;
mod swarm;
mod timeline;
mod timeline_blocks;
mod timeline_footer;
mod timeline_live;
mod timeline_window;
mod turn_diff;
mod topbar;
mod view;
#[cfg(test)]
mod visual;
#[cfg(test)]
mod visual_composer;
#[cfg(test)]
mod visual_fixture;
#[cfg(test)]
mod visual_sidebar;
mod welcome;
mod window_chrome;
mod window_resize;
mod workbench;
mod worker;
mod worker_process;
mod workspace;

#[allow(dead_code)]
mod agent_resources;
#[allow(dead_code)]
mod attachments;
mod browser_preview;
#[cfg(target_os = "windows")]
#[allow(dead_code, unsafe_op_in_unsafe_fn)]
mod computer_use_win;
#[cfg(target_os = "windows")]
#[allow(dead_code)]
mod computer_use_win_gfx;
#[allow(dead_code)]
mod config;
#[allow(dead_code)]
mod data_dir;
#[allow(dead_code, unused_imports)]
mod external;
#[allow(dead_code)]
mod files;
#[allow(dead_code)]
mod git;
#[allow(dead_code)]
mod memory;
#[allow(dead_code)]
mod orchestration;
mod pi_runtime_command;
#[allow(dead_code)]
mod sessions;
mod shells;
mod terminal;
#[allow(dead_code)]
mod usage;
#[allow(dead_code)]
mod win_console;

fn main() -> Result<(), cpui::Error> {
    crash_log::install();
    let result = app::launch();
    if let Err(ref error) = result {
        crash_log::record_error(&error.to_string());
    }
    result
}
