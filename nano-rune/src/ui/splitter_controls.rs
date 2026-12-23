//! The splitter's Branches control (`paramsPanel/splitBranches.ts`).

use crate::app_state::AppState;
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model::*;
use crate::theme::{Theme, apply_control_box, argb};
use crate::ui::widgets::{ButtonLook, skinned_button};
use rune::{El, col, row, text};

/// How many parallel branches the split has, and what each gets.
pub fn build_splitter_controls(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let (branch_count, min_occupied) = s
        .client
        .active_preset
        .as_ref()
        .map(|p| {
            let out_edges: Vec<&GraphEdge> = p.graph.edges.iter().filter(|e| e.from == node.id).collect();
            let cnt = out_edges.len().max(2) as i32;
            let mut occ_count = 0i32;

            for e in &out_edges {
                let is_empty_direct = p.graph.find_node(&e.to).is_some_and(|n| is_mixer_type(&n.node_type));

                if !is_empty_direct {
                    occ_count += 1;
                }
            }

            (cnt, occ_count.max(2))
        })
        .unwrap_or((2, 2));

    let options = (2..=4).map(|count: i32| {
        let id = node.id.clone();
        let blocked = count < min_occupied;
        skinned_button(
            &format!("split/br/{count}"),
            theme,
            &s.assets,
            if branch_count == count {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(&count.to_string()),
            Some(34.0),
            26.0,
            11.0,
            blocked,
            move |s| {
                if count != branch_count {
                    s.proto.set_split_branch_count(&id, count);
                }
            },
        )
        .help(if blocked {
            tr("effects.takeTheEffectsOffA").to_string()
        } else {
            tr_args("effects.parallelBranches", &[("count", &count)])
        })
    });

    let routing_hint = {
        let count = branch_count.clamp(1, 4);
        let rest = |what: &str| -> String {
            if count <= 2 {
                String::new()
            } else if count == 3 {
                tr_args("effects.branch3Gets", &[("what", &what)])
            } else {
                tr_args("effects.branches3And4Get", &[("what", &what)])
            }
        };

        match node.param("mode", 0.0).round() as i32 {
            1 => tr_args("effects.positionMovesTheSignalFrom", &[("count", &count)]),
            2 => tr("effects.onlyTheChosenBranchPlays").to_string(),
            3 => tr_args("effects.softPlayingToBranch1", &[("rest", &rest("everything"))]),
            4 => {
                if count == 2 {
                    tr("effects.notesBelowTheSplitNote").to_string()
                } else {
                    tr_args("effects.notesToBranches1To", &[("count", &count)])
                }
            }
            5 => tr_args("effects.leftToBranch1Right", &[("rest", &rest("both"))]),
            _ => String::new(),
        }
    };

    let card = col()
        .px(16.0)
        .py(12.0)
        .gap(8.0)
        .child(
            text(tr_upper("effects.branches2"))
                .font(theme.control_text_style(&theme.skin.group_title))
                .color(argb(theme.skin.group_title.colour)),
        )
        .child(row().gap(6.0).label(tr("effects.parallelBranches2")).children(options))
        .children((!routing_hint.is_empty()).then(|| {
            text(routing_hint)
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_secondary())
                .w_full()
                .wrap()
        }))
        .child(
            text(tr("effects.newBranchesStartEmptyOnly"))
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        );
    apply_control_box(card, &theme.skin.group, Some(theme.corner(theme.skin.group.radius)))
}
