//! ViewModel structs & builders for Tones (Community, Your Presets, TONE3000, Library) and Setlist Performance Pads.

use super::chrome::{FolderRowVm, PresetRowVm};
use super::SimpleItemVm;
use crate::app_state::AppState;
use std::collections::HashSet;

#[derive(Clone, Debug, Default)]
pub struct TonesVm {
    pub activeTab: i64,
    pub accountLabel: String,
    pub communitySection: i64,
    pub communityFilter: String,
    pub communityTagLabel: String,
    pub communitySortLabel: String,
    pub communityStatus: String,
    pub communityItems: Vec<ToneCardVm>,
    pub presetFolders: Vec<FolderRowVm>,
    pub localSortLabel: String,
    pub setlistOpen: bool,
    pub userPresets: Vec<PresetRowVm>,
    pub t3kMode: i64,
    pub t3kTab: String,
    pub t3kGearLabel: String,
    pub t3kSortLabel: String,
    pub t3kStatus: String,
    pub t3kHasKey: bool,
    pub t3kItems: Vec<ToneCardVm>,
    pub libSource: String,
    pub libKind: String,
    pub libKindLabel: String,
    pub libFavsOnly: bool,
    pub libArchLabel: String,
    pub libSortLabel: String,
    pub libSelectedCount: i64,
    pub libItems: Vec<LibraryRowVm>,
}

#[derive(Clone, Debug, Default)]
pub struct ToneCardVm {
    pub id: String,
    pub title: String,
    pub author: String,
    pub subtitle: String,
    pub badge: String,
    pub installed: bool,
    pub previewing: bool,
}

#[derive(Clone, Debug, Default)]
pub struct LibraryRowVm {
    pub id: String,
    pub name: String,
    pub group: String,
    pub kind: String,
    pub arch: String,
    pub favorite: bool,
    pub selected: bool,
}


#[derive(Clone, Debug, Default)]
pub struct SetlistVm {
    pub effectsMode: bool,
    pub padCount: i64,
    pub padCountLabel: String,
    pub editingBank: bool,
    pub editMode: bool,
    pub banks: Vec<SimpleItemVm>,
    pub pads: Vec<PadVm>,
}

#[derive(Clone, Debug, Default)]
pub struct PadVm {
    pub idx: i64,
    pub number: String,
    pub title: String,
    pub subtitle: String,
    pub active: bool,
    pub assigned: bool,
}


pub(super) fn build_tones_vm(s: &AppState) -> TonesVm {
    let community_items = s
        .client
        .ext
        .community_items
        .iter()
        .take(48)
        .map(|it| ToneCardVm {
            id: it.id.clone(),
            title: it.title.clone(),
            author: it.creator_name.clone(),
            subtitle: it.description.clone(),
            badge: if it.kind == "pack" { "PACK".into() } else { "PRESET".into() },
            installed: it.installed,
            previewing: s.client.ext.previewing_community_title == it.title && !it.title.is_empty(),
        })
        .collect();

    let mut preset_folders = vec![
        FolderRowVm {
            id: String::new(),
            name: "All Presets".into(),
            count: s.client.preset_list.len() as i64,
            depth: 0,
            active: s.tones_local_folder.is_empty(),
        },
        FolderRowVm {
            id: "__favorites__".into(),
            name: "Favorites".into(),
            count: s.client.favorite_preset_ids.len() as i64,
            depth: 0,
            active: s.tones_local_folder == "__favorites__",
        },
    ];
    for f in &s.client.ext.preset_folders {
        let mut set = HashSet::new();
        f.collect_all_preset_ids(&mut set);
        preset_folders.push(FolderRowVm {
            id: f.id.clone(),
            name: f.name.clone(),
            count: set.len() as i64,
            depth: 0,
            active: s.tones_local_folder == f.id,
        });
    }

    let lq = s.tones_local_search.text.trim().to_lowercase();
    let mut user_presets: Vec<PresetRowVm> = s
        .client
        .preset_list
        .iter()
        .filter(|p| {
            if s.tones_local_folder == "__favorites__" {
                s.client.favorite_preset_ids.contains(&p.id)
            } else {
                true
            }
        })
        .filter(|p| lq.is_empty() || p.name.to_lowercase().contains(&lq) || p.category.to_lowercase().contains(&lq))
        .map(|p| {
            let rating = s.client.ext.preset_ratings.get(&p.id).copied().unwrap_or(0) as i64;
            PresetRowVm {
                id: p.id.clone(),
                name: p.name.clone(),
                category: p.category.clone(),
                isFactory: p.source == "factory",
                isActive: s.client.active_preset_id == p.id,
                isFavorite: s.client.favorite_preset_ids.contains(&p.id),
                rating,
                ratingText: if rating > 0 { "★".repeat(rating.clamp(0, 5) as usize) } else { String::new() },
            }
        })
        .collect();
    if s.tones_local_sort_rating {
        user_presets.sort_by(|a, b| b.rating.cmp(&a.rating).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    } else {
        user_presets.sort_by_cached_key(|p| p.name.to_lowercase());
    }
    user_presets.truncate(80);

    let t3k_items = s
        .client
        .ext
        .t3k_tones
        .iter()
        .take(40)
        .map(|it| ToneCardVm {
            id: it.id.clone(),
            title: it.title.clone(),
            author: it.creator.clone(),
            subtitle: it.gear.clone(),
            badge: it.format.to_uppercase(),
            installed: false,
            previewing: false,
        })
        .collect();

    let mut lib_items = Vec::new();
    let q = s.tones_lib_search.text.trim().to_lowercase();
    let favs_only = s.tones_lib_source == "favorites";
    for (kind, list) in &s.client.resources {
        if s.tones_lib_kind != "all" && !kind.eq_ignore_ascii_case(&s.tones_lib_kind) {
            continue;
        }
        for r in list {
            if favs_only && !r.favorite {
                continue;
            }
            if s.tones_lib_arch != "any" && !r.architecture.eq_ignore_ascii_case(&s.tones_lib_arch) {
                continue;
            }
            if !q.is_empty() && !r.name.to_lowercase().contains(&q) {
                continue;
            }
            let sel_key = format!("lib:{}", r.id);
            lib_items.push(LibraryRowVm {
                id: r.id.clone(),
                name: r.name.clone(),
                group: if r.category.is_empty() { kind.to_uppercase() } else { r.category.clone() },
                kind: kind.to_uppercase(),
                arch: r.architecture.clone(),
                favorite: r.favorite,
                selected: s.tones_lib_selected.contains(&sel_key),
            });
            if lib_items.len() >= 100 {
                break;
            }
        }
    }
    if s.tones_lib_sort == "name" || s.tones_lib_sort.is_empty() {
        lib_items.sort_by_cached_key(|r| r.name.to_lowercase());
    }

    let comm_filter = match s.tones_community_section {
        1 => "packs",
        2 => "installed",
        3 => "mine",
        _ => "presets",
    }
    .to_string();

    TonesVm {
        activeTab: s.tones_tab as i64,
        accountLabel: s
            .client
            .ext
            .app_settings
            .get("toneSharing.username")
            .and_then(|v| v.as_str())
            .filter(|u| !u.is_empty())
            .unwrap_or("Sign In")
            .to_string(),
        communitySection: s.tones_community_section as i64,
        communityFilter: comm_filter,
        communityTagLabel: if s.tones_community_tag.is_empty() { "All tags".into() } else { s.tones_community_tag.clone() },
        communitySortLabel: match s.tones_community_sort.as_str() {
            "recent" => "Newest",
            "featured" => "Featured",
            _ => "Most Popular",
        }
        .into(),
        communityStatus: if s.client.ext.community_loading {
            "Loading community tones…".into()
        } else {
            format!("{} tones", s.client.ext.community_items.len())
        },
        communityItems: community_items,
        presetFolders: preset_folders,
        localSortLabel: if s.tones_local_sort_rating { "Top Rated".into() } else { "Name A–Z".into() },
        setlistOpen: s.tones_local_setlist_open,
        userPresets: user_presets,
        t3kMode: s.tones_t3k_mode as i64,
        t3kTab: if s.tones_t3k_category.is_empty() {
            "featured".into()
        } else {
            s.tones_t3k_category.clone()
        },
        t3kGearLabel: match s.tones_t3k_category.as_str() {
            "amp" => "Amps",
            "pedal" => "Pedals",
            "ir" => "IRs",
            "full-rig" => "Full Rigs",
            _ => "All Gear",
        }
        .into(),
        t3kSortLabel: match s.tones_t3k_sort.as_str() {
            "trending" => "Trending",
            "newest" => "Newest",
            "best" => "Best Match",
            _ => "Most Popular",
        }
        .into(),
        t3kStatus: if s.client.ext.t3k_loading {
            "Loading TONE3000…".into()
        } else {
            format!("{} results", s.client.ext.t3k_tones.len())
        },
        t3kHasKey: s.client.ext.t3k_oauth.status == "connected",
        t3kItems: t3k_items,
        libSource: s.tones_lib_source.clone(),
        libKind: s.tones_lib_kind.clone(),
        libKindLabel: match s.tones_lib_kind.as_str() {
            "nam" => "NAM",
            "ir" => "IRs",
            "aidax" => "AIDA-X",
            _ => "All kinds",
        }
        .into(),
        libFavsOnly: favs_only,
        libArchLabel: match s.tones_lib_arch.as_str() {
            "A2" => "A2",
            "A1" => "A1",
            _ => "Any Arch",
        }
        .into(),
        libSortLabel: match s.tones_lib_sort.as_str() {
            "modified" => "Modified",
            "size" => "Size",
            _ => "Name",
        }
        .into(),
        libSelectedCount: s.tones_lib_selected.len() as i64,
        libItems: lib_items,
    }
}


pub(super) fn build_setlist_vm(s: &AppState) -> SetlistVm {
    let sl = &s.client.ext.setlists;
    let pad_count = sl.pad_count.clamp(4, 8);
    let bank_idx = sl
        .banks
        .iter()
        .position(|b| b.id == sl.active_setlist_id)
        .unwrap_or(0);
    let active_bank = sl.banks.get(bank_idx);

    let banks = sl
        .banks
        .iter()
        .map(|b| SimpleItemVm {
            id: b.id.clone(),
            name: b.name.clone(),
            detail: format!("Bank {}", b.bank_number),
            active: active_bank.is_some_and(|ab| ab.id == b.id),
            badge: String::new(),
        })
        .collect();

    let effects_mode = sl.effects_mode && s.client.ext.feature_enabled("effectsPerformancePads");
    let mut pads = Vec::new();
    if effects_mode {
        if let Some(p) = &s.client.active_preset {
            for (idx, n) in p
                .graph
                .nodes
                .iter()
                .filter(|n| n.id != crate::model::INPUT_NODE_ID && n.id != crate::model::OUTPUT_NODE_ID)
                .take(pad_count)
                .enumerate()
            {
                pads.push(PadVm {
                    idx: idx as i64,
                    number: format!("{}", idx + 1),
                    title: s.client.node_display_name(n),
                    subtitle: if n.enabled { "ON".into() } else { "BYPASSED".into() },
                    active: n.enabled,
                    assigned: true,
                });
            }
        }
    } else {
        for idx in 0..pad_count {
            let assigned_pid = active_bank
                .and_then(|b| b.slots.get(idx))
                .filter(|pid| !pid.is_empty());
            let (title, subtitle, active) = if let Some(pid) = assigned_pid {
                let p = s.client.find_preset_summary(pid);
                (
                    p.map(|x| x.name.clone()).unwrap_or_else(|| pid.clone()),
                    p.map(|x| x.category.clone()).unwrap_or_default(),
                    s.client.active_preset_id == *pid,
                )
            } else {
                ("Empty Pad".into(), String::new(), false)
            };
            pads.push(PadVm {
                idx: idx as i64,
                number: format!("{}", idx + 1),
                title,
                subtitle,
                active,
                assigned: assigned_pid.is_some(),
            });
        }
    }

    SetlistVm {
        effectsMode: effects_mode,
        padCount: pad_count as i64,
        padCountLabel: format!("{pad_count} Pads"),
        editingBank: s.setlist_editing_bank,
        editMode: s.setlist_editing_bank,
        banks,
        pads,
    }
}
