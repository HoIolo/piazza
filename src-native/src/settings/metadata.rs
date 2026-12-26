use crate::sidebar_icons::{Glyph, settings as icons};

use super::section::Section;

pub struct Item {
    pub section: Section,
    pub label: &'static str,
    pub subtitle: &'static str,
    pub icon: Glyph,
    keywords: &'static str,
}

impl Item {
    pub fn matches(&self, query: &str) -> bool {
        self.label.to_lowercase().contains(query)
            || self.keywords.split('|').any(|word| word.contains(query))
    }
}

pub const GROUPS: [(&str, &[Item]); 3] = [
    (
        "偏好设置",
        &[
            Item {
                section: Section::Appearance,
                label: "外观",
                icon: icons::PALETTE,
                subtitle: "切换明暗模式、个性化主题配色、强调色、对比度与对话字号",
                keywords: "主题|浅色|深色|暗黑|配色|个性化|皮肤|强调色|对比度|护眼|catppuccin|tokyo|nord|gruvbox|字号|字体|theme|accent|font",
            },
            Item {
                section: Section::Shortcuts,
                label: "快捷键",
                icon: icons::KEYBOARD,
                subtitle: "Piazza 全局与聊天编辑快捷键一览",
                keywords: "键盘|快捷键|命令面板|shortcut",
            },
            Item {
                section: Section::Utilities,
                label: "实用性功能",
                icon: icons::TOOLS,
                subtitle: "按需开启辅助功能，设置适用于所有项目",
                keywords: "实用功能|实验性功能|rsi|经验|影子模式|编码|定位|修改|验证",
            },
        ],
    ),
    (
        "Agent 与能力",
        &[
            Item {
                section: Section::Models,
                label: "模型与账号",
                icon: icons::LAYERS,
                subtitle: "连接服务商后，可在聊天输入框中选择模型。",
                keywords: "provider|api|key|模型|上下文|endpoint|baseurl|服务商|账号|订阅|自定义|密钥|oauth|推理",
            },
            Item {
                section: Section::Usage,
                label: "Token 消耗",
                icon: icons::USAGE,
                subtitle: "查看各模型、每日趋势与后台记忆整理等任务的 Token 消耗统计",
                keywords: "token|消耗|用量|统计|usage|cost|模型|缓存|记忆|dream|图表|费用",
            },
            Item {
                section: Section::Instructions,
                label: "全局指令",
                icon: icons::DOCUMENT,
                subtitle: "编辑全局 AGENTS.md，对所有项目的会话生效",
                keywords: "agents.md|系统提示|规范|指令|prompt|instructions",
            },
            Item {
                section: Section::Memory,
                label: "记忆",
                icon: icons::MEMORY,
                subtitle: "管理全局与当前项目的长期记忆、后台自动提炼与 Dream 去重整理",
                keywords: "memory|记忆|长期记忆|偏好|项目记忆|交接|handoff|自动提炼|dream|去重|整理|历史会话|session_search",
            },
            Item {
                section: Section::Skills,
                label: "技能",
                icon: icons::FOLDER,
                subtitle: "浏览、创建和编辑全局与项目级 SKILL.md 技能",
                keywords: "skill|技能|skill.md|能力",
            },
            Item {
                section: Section::Mcp,
                label: "MCP 服务器",
                icon: icons::SERVER,
                subtitle: "管理全局 mcp.json 中的外部工具与服务连接",
                keywords: "mcp|stdio|http|sse|工具|服务器",
            },
            Item {
                section: Section::Packages,
                label: "扩展与包",
                icon: icons::PACKAGE,
                subtitle: "查看本地扩展脚本并管理 settings.json 中的扩展包",
                keywords: "扩展|插件|包|npm|git|package|extension",
            },
        ],
    ),
    (
        "系统",
        &[
            Item {
                section: Section::System,
                label: "运行时与系统",
                icon: icons::MONITOR,
                subtitle: "内置 Pi SDK、网络代理、执行容错与配置数据目录",
                keywords: "pi|路径|运行时|代理|proxy|http|socks5|网络|连接测试|跟随系统|自定义代理|配置目录|数据|压缩|上下文|重试|图片|桌面控制|computer use|ocu|录屏|辅助功能|光标",
            },
            Item {
                section: Section::About,
                label: "关于",
                icon: icons::INFO,
                subtitle: "版本号与自动更新",
                keywords: "版本|更新|升级|about|version|update",
            },
        ],
    ),
];

pub fn section_item(section: Section) -> &'static Item {
    GROUPS
        .iter()
        .flat_map(|(_, items)| *items)
        .find(|item| item.section == section)
        .expect("settings section")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_settings_by_the_actual_control_keywords() {
        for (query, section) in [
            ("代理", Section::System),
            ("rsi", Section::Utilities),
            ("影子模式", Section::Utilities),
            ("tokyo", Section::Appearance),
            ("endpoint", Section::Models),
            ("token", Section::Usage),
            ("消耗", Section::Usage),
        ] {
            assert!(section_item(section).matches(query));
        }
        assert!(!section_item(Section::About).matches("代理"));
    }
}
