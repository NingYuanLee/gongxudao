//! Both the desktop context menu and Animation settings use this catalog of named actions.
use super::{choices, Choice};
use crate::{
    commands::*,
    config::follow::{Follow, Motion},
    pet::behavior::Mode,
    wide,
};
use std::ptr::null;
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

/// 右键、设置和悬停菜单遵循同一分类顺序、名称和动作配对。
pub(crate) const GROUPS: [(&str, &str, &str); 5] = [
    ("日常", "日常", "day"),
    ("居家", "居家", "home"),
    ("兴趣与专注", "兴趣", "focus"),
    ("运动", "运动", "sport"),
    ("心情", "心情", "feeling"),
];

/// 每种姿态在原目录中有且只有两段动作。以轨道和姿态配对，不依赖文件名的 A/B 后缀。
pub(crate) fn scenes(group: usize) -> impl Iterator<Item = (usize, usize)> {
    let items = choices();
    let name = GROUPS[group].0;
    items.iter().enumerate().filter_map(move |(i, c)| {
        if !c.is_scene() || c.group != name {
            return None;
        }
        items
            .iter()
            .enumerate()
            .skip(i + 1)
            .find(|(_, other)| other.scene_id() == c.scene_id())
            .map(|(j, _)| (i, j))
    })
}

unsafe fn item(parent: HMENU, id: usize, name: &str, selected: bool) {
    let flags = MF_STRING | if selected { MF_CHECKED } else { 0 };
    AppendMenuW(parent, flags, id, wide(name).as_ptr());
}
unsafe fn sub(parent: HMENU, title: &str, active: bool) -> HMENU {
    let child = CreatePopupMenu();
    if child.is_null() {
        return child;
    }
    let flags = MF_POPUP | if active { MF_CHECKED } else { 0 };
    if AppendMenuW(parent, flags, child as usize, wide(title).as_ptr()) == 0 {
        DestroyMenu(child);
        return std::ptr::null_mut();
    }
    child
}

/// 表情和微动作复用原画动作编号。改偏好不会发起点播或改变当前模式。
pub(crate) fn preference(mut follow: Follow, id: usize) -> Option<Follow> {
    match id {
        PET_FACE_AUTO => follow.face = None,
        PET_FACE_CALM => follow.face = Some(0),
        PET_CLIP_FIRST..=PET_CLIP_LAST => {
            let c = choices().get(id - PET_CLIP_FIRST)?;
            if c.mode != 2 {
                return None;
            }
            if c.pose == 0 {
                let (motion, _) = Motion::ITEMS.into_iter().find(|(_, key)| *key == c.key)?;
                follow.motions.toggle(motion);
            } else {
                follow.face = Some(c.pose as usize);
            }
        }
        _ => return None,
    }
    Some(follow)
}

unsafe fn follow_menu(menu: HMENU, prefs: Follow) {
    let faces = sub(menu, "表情", false);
    item(faces, PET_FACE_AUTO, "自动表情", false);
    item(faces, PET_FACE_CALM, "平静", false);
    let mut selected = if prefs.face.is_some() { 1 } else { 0 };
    for (i, c) in choices()
        .iter()
        .enumerate()
        .filter(|(_, c)| c.mode == 2 && c.pose > 0)
    {
        if prefs.face == Some(c.pose as usize) {
            selected = GetMenuItemCount(faces) as u32;
        }
        item(
            faces,
            PET_CLIP_FIRST + i,
            &format!("{} · {}", c.title, c.name),
            false,
        );
    }
    CheckMenuRadioItem(
        faces,
        0,
        (GetMenuItemCount(faces) - 1) as u32,
        selected,
        MF_BYPOSITION,
    );
    let micro = sub(menu, "微动作", false);
    for (motion, key) in Motion::ITEMS {
        if let Some((i, c)) = choices()
            .iter()
            .enumerate()
            .find(|(_, c)| c.mode == 2 && c.pose == 0 && c.key == key)
        {
            let title = if motion == Motion::LeftEar {
                "左耳轻抖"
            } else {
                c.name
            };
            item(
                micro,
                PET_CLIP_FIRST + i,
                title,
                prefs.motions.enabled(motion),
            );
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct State {
    pub mode: Mode,
    pub follow: Follow,
    pub current: Option<Choice>,
    pub cuju_auto: bool,
}
impl State {
    pub(crate) unsafe fn append(self, menu: HMENU) {
        let start = GetMenuItemCount(menu) as u32;
        let mut selected = start;
        for (i, mode) in Mode::ALL.into_iter().enumerate() {
            if self.mode == mode {
                selected = start + i as u32
            }
            let child = sub(menu, mode.label(), false);
            if child.is_null() {
                return;
            }
            self.populate(child, mode);
            if self.mode == Mode::Notification && matches!(mode, Mode::Scene | Mode::Cuju) {
                EnableMenuItem(menu, start + i as u32, MF_BYPOSITION | MF_GRAYED);
            }
        }
        CheckMenuRadioItem(
            menu,
            start,
            start + Mode::ALL.len() as u32 - 1,
            selected,
            MF_BYPOSITION,
        );
    }

    unsafe fn populate(self, menu: HMENU, mode: Mode) {
        match mode {
            Mode::Follow => {
                follow_menu(menu, self.follow);
                if matches!(self.mode, Mode::Scene | Mode::Cuju) {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                    item(menu, PET_FOLLOW, "恢复跟随", false);
                }
            }
            Mode::Notification => {
                item(menu, PET_CALL, "举喇叭喊话", false);
                if self.mode == Mode::Notification {
                    EnableMenuItem(menu, PET_CALL as u32, MF_BYCOMMAND | MF_GRAYED);
                }
            }
            Mode::Scene => scene_menu(menu, self.current),
            Mode::Cuju => {
                item(
                    menu,
                    PET_CUJU,
                    if self.mode == Mode::Cuju {
                        "结束本局"
                    } else {
                        "开始一局"
                    },
                    false,
                );
                item(menu, CUJU_AUTO, "拖拽时自动开启", self.cuju_auto);
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                item(menu, CUJU_SCORES, "蹴鞠积分", false);
            }
        }
    }
}

unsafe fn scene_menu(scenes_menu: HMENU, current: Option<Choice>) {
    for (g, &(name, _, _)) in GROUPS.iter().enumerate() {
        let section = sub(
            scenes_menu,
            name,
            current.is_some_and(|c| c.is_scene() && c.group == name),
        );
        for (a, b) in scenes(g) {
            let first = choices()[a];
            let branch = sub(
                section,
                first.title,
                current.is_some_and(|c| c.scene_id() == first.scene_id()),
            );
            for i in [a, b] {
                let c = choices()[i];
                item(branch, PET_CLIP_FIRST + i, c.name, current == Some(c));
            }
        }
    }
}

pub(crate) unsafe fn choose(owner: HWND, button: HWND, mode: Mode, state: State) -> usize {
    if owner.is_null() || button.is_null() {
        return 0;
    }
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return 0;
    }
    state.populate(menu, mode);
    let mut area = Default::default();
    GetWindowRect(button, &mut area);
    let id = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        area.left,
        area.bottom,
        0,
        owner,
        null(),
    );
    DestroyMenu(menu);
    id as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn commands(menu: HMENU, entries: &mut Vec<(usize, bool)>) {
        assert!(!menu.is_null());
        for n in 0..GetMenuItemCount(menu) {
            let child = GetSubMenu(menu, n);
            if !child.is_null() {
                commands(child, entries);
                continue;
            }
            let flags = GetMenuState(menu, n as u32, MF_BYPOSITION);
            if flags & MF_SEPARATOR == 0 {
                entries.push((GetMenuItemID(menu, n) as usize, flags & MF_CHECKED != 0));
            }
        }
    }

    #[test]
    fn each_action_is_reachable_once_and_follow_settings_are_independent() {
        unsafe {
            let count = choices().len();
            assert!(PET_CLIP_FIRST + count - 1 <= PET_CLIP_LAST);
            for (g, titles) in [
                [
                    "溜达",
                    "无聊",
                    "卖萌",
                    "悠闲",
                    "购物",
                    "喝水",
                    "干饭",
                    "搬东西",
                ],
                [
                    "睡觉",
                    "上厕所",
                    "做饭",
                    "打扫房间",
                    "整理物品",
                    "浇花",
                    "泡澡",
                    "洗衣服",
                ],
            ]
            .iter()
            .enumerate()
            {
                assert_eq!(
                    scenes(g)
                        .map(|(a, _)| choices()[a].title)
                        .collect::<Vec<_>>(),
                    titles
                );
            }
            let mut expected = vec![
                PET_CALL,
                PET_FACE_AUTO,
                PET_FACE_CALM,
                PET_CUJU,
                CUJU_AUTO,
                CUJU_SCORES,
            ];
            expected.extend(PET_CLIP_FIRST..PET_CLIP_FIRST + count);
            let mut prefs = Follow::default();
            for i in 0..=count {
                let id = if i == count {
                    PET_FACE_CALM
                } else {
                    PET_CLIP_FIRST + i
                };
                let scene = choices().get(i).copied().filter(|c| c.is_scene());
                let prior = prefs;
                let next = preference(prefs, id);
                if let Some(next) = next {
                    if next.face != prefs.face {
                        assert_eq!(next.motions, prefs.motions);
                    } else {
                        assert_ne!(next.motions, prefs.motions);
                        assert_eq!(preference(next, id), Some(prior));
                    }
                    prefs = next;
                } else {
                    assert!(scene.is_some());
                }
                let menu = CreatePopupMenu();
                State {
                    mode: if scene.is_some() {
                        Mode::Scene
                    } else {
                        Mode::Follow
                    },
                    current: scene,
                    follow: prefs,
                    cuju_auto: true,
                }
                .append(menu);
                assert_eq!(GetMenuItemCount(menu), 4);
                let follow = GetSubMenu(menu, 0);
                let faces = GetSubMenu(follow, 0);
                let motions = GetSubMenu(follow, 1);
                assert_eq!(GetMenuItemCount(faces), 9);
                assert_eq!(GetMenuItemCount(motions), 12);
                let mut list = Vec::new();
                commands(faces, &mut list);
                let selected = list
                    .iter()
                    .filter(|(_, on)| *on)
                    .map(|(n, _)| *n)
                    .collect::<Vec<_>>();
                assert_eq!(selected.len(), 1);
                assert_eq!(preference(prefs, selected[0]), Some(prefs));
                for (j, (motion, _)) in Motion::ITEMS.into_iter().enumerate() {
                    let key = GetMenuItemID(motions, j as i32) as usize;
                    let value = GetMenuState(motions, j as u32, MF_BYPOSITION) & MF_CHECKED != 0;
                    assert_eq!(value, prefs.motions.enabled(motion));
                    assert_ne!(
                        value,
                        preference(prefs, key).unwrap().motions.enabled(motion)
                    );
                }
                let scenes_menu = GetSubMenu(menu, 2);
                assert_eq!(GetMenuItemCount(scenes_menu), 5);
                for n in 0..5 {
                    let group = GetSubMenu(scenes_menu, n);
                    assert_eq!(GetMenuItemCount(group), 8);
                    for j in 0..8 {
                        assert_eq!(GetMenuItemCount(GetSubMenu(group, j)), 2);
                    }
                }
                list.clear();
                commands(scenes_menu, &mut list);
                assert_eq!(
                    list.iter()
                        .filter_map(|(n, on)| on.then_some(*n))
                        .collect::<Vec<_>>(),
                    scene.map(|_| id).into_iter().collect::<Vec<_>>()
                );
                list.clear();
                commands(menu, &mut list);
                list.sort_by_key(|(key, _)| *key);
                let actions = list.iter().map(|(id, _)| *id);
                let wanted = scene
                    .map(|_| PET_FOLLOW)
                    .into_iter()
                    .chain(expected.iter().copied());
                assert_eq!(actions.collect::<Vec<_>>(), wanted.collect::<Vec<_>>());
                DestroyMenu(menu);
            }
            assert_eq!(preference(prefs, PET_FACE_AUTO).unwrap().face, None);
        }
    }
}
