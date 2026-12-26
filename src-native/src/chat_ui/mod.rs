pub mod assistant;
pub mod assistant_footer;
pub mod attachments;
pub mod bash_item;
pub mod code_block;
pub mod dialog_body;
pub mod dialog_card;
pub mod error_block;
#[cfg(test)]
mod error_block_tests;
pub mod error_text;
pub mod exchange;
pub mod exchange_merge;
#[cfg(test)]
mod exchange_merge_tests;
pub mod exchange_rail;
mod exchange_rail_preview;
#[cfg(test)]
mod exchange_rail_tests;
pub mod exchange_tools;
pub mod exchange_view;
pub mod file_change_card;
pub mod file_change_collect;
pub mod file_change_rows;
pub mod format;
pub mod live_steer;
#[cfg(test)]
mod live_steer_tests;
pub mod markdown_table;
pub mod message_images;
pub mod motion;
pub(crate) mod phase;
#[cfg(test)]
mod phase_tests;
pub mod process_area;
pub mod questionnaire;
pub mod questionnaire_custom;
pub mod questionnaire_keys;
pub mod questionnaire_parse;
pub mod questionnaire_rows;
#[cfg(test)]
mod resume_tests;
pub mod rpc;
pub mod rpc_actions;
pub mod send_flight;
#[cfg(test)]
mod send_flight_tests;
pub mod skeleton;
pub mod state;
pub mod status_line;
#[cfg(test)]
mod steer_spacing_tests;
pub mod stream_reveal;
#[cfg(test)]
mod stream_reveal_tests;
pub mod subagent_card;
#[cfg(test)]
mod subagent_card_tests;
pub mod thinking;
pub mod token_metrics;
pub mod tool_block;
mod tool_copy;
pub mod tool_details;
pub mod tool_format;
pub mod tool_group;
pub mod tool_icons;
mod tool_images;
#[cfg(test)]
mod tool_interaction_tests;
mod tool_row;
pub mod tool_scroll;
mod tool_thumbnail;
pub mod types;
pub mod user_edit;
pub mod user_message;

#[cfg(test)]
mod typography_tests;
#[cfg(test)]
pub mod visual_chat;
#[cfg(test)]
mod visual_chat_tests;
#[cfg(test)]
mod visual_parity_tests;

pub use state::UiState;

pub fn divider(ui: &mut cpui::Ui<'_>, color: cpui::Color) {
    ui.row().w_fill().h(1.0).bg(color);
}

pub fn trim_caches() {
    tool_thumbnail::trim_cache();
}
