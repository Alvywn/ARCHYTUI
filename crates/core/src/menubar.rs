#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: u32,
    pub width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub id: u32,
    pub x: f32,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub left: f32,
    pub right: f32,
}

pub fn layout(screen_w: f32, margin: f32, left: &[Item], right: &[Item], gap: Option<Gap>) -> (Vec<Placed>, Vec<Placed>) {
    let left_limit = gap.map(|g| g.left - margin).unwrap_or(screen_w - margin);
    let mut l_out = Vec::new();
    let mut x = margin;
    for it in left {
        if x + it.width > left_limit {
            break;
        }
        l_out.push(Placed { id: it.id, x, w: it.width });
        x += it.width;
    }
    let right_limit = gap.map(|g| g.right + margin).unwrap_or(margin);
    let mut r_out = Vec::new();
    let mut rx = screen_w - margin;
    for it in right {
        if rx - it.width < right_limit {
            break;
        }
        rx -= it.width;
        r_out.push(Placed { id: it.id, x: rx, w: it.width });
    }
    (l_out, r_out)
}

pub fn hit(placed: &[Placed], x: f32) -> Option<u32> {
    placed.iter().find(|p| x >= p.x && x < p.x + p.w).map(|p| p.id)
}

pub fn bar_height(dpi: f32, notch_height_dp: Option<f32>) -> f32 {
    (notch_height_dp.unwrap_or(26.0) * dpi).round()
}

/// AppsFolder targets use a launch identity that must never become a Rail caption.
pub fn app_caption(path: &str, friendly: &str, title: &str, catalog: Option<&str>, fallback: &str) -> String {
    let packaged = path.get(..6).is_some_and(|prefix| prefix.eq_ignore_ascii_case("shell:"))
        || path.split_once('?').is_some_and(|(exe, _)| {
            exe.rsplit(['\\', '/']).next().is_some_and(|file| file.eq_ignore_ascii_case("ApplicationFrameHost.exe"))
        });
    if packaged {
        return [catalog.unwrap_or(""), title, fallback].into_iter().map(str::trim)
            .find(|s| !s.is_empty() && !s.contains('\\') && !s.split_once('!').is_some_and(|(family, _)| family.contains('_')) && !s.starts_with("ms-resource:"))
            .unwrap_or(fallback).to_owned();
    }
    if !friendly.trim().is_empty() { return friendly.trim().to_owned(); }
    crate::dock::items::name_from_path(path)
}

/// Fit the caption once when arranging the Rail, using the current font and DPI.
pub fn fit_caption(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> String {
    if measure(text) <= width { return text.to_owned(); }
    let mut prefix = String::new();
    for ch in text.chars() {
        prefix.push(ch);
        prefix.push('\u{2026}');
        if measure(&prefix) > width {
            prefix.pop();
            prefix.pop();
            break;
        }
        prefix.pop();
    }
    prefix.truncate(prefix.trim_end().len());
    prefix.push('\u{2026}');
    prefix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_caption_uses_catalog_then_title_and_keeps_ids_out_of_the_rail() {
        let id = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
        let path = format!("shell:AppsFolder\\{id}");
        assert_eq!(app_caption(&path, "", "System", Some("Settings"), "App"), "Settings");
        assert_eq!(app_caption(&path, "", "Settings", None, "App"), "Settings");
        assert_eq!(app_caption(&path, "", id, Some(id), "App"), "App");
        assert_eq!(app_caption("ApplicationFrameHost.exe?Clock", "", "Clock", None, "App"), "Clock");
        assert_eq!(app_caption("Paint.exe", "Paint", "Document", None, "App"), "Paint");
    }

    #[test]
    fn caption_width_includes_the_ellipsis() {
        let width = |s: &str| s.chars().count() as f32;
        assert_eq!(fit_caption("Paint", 5.0, width), "Paint");
        assert_eq!(fit_caption("Caf\u{e9} application", 5.0, width), "Caf\u{e9}\u{2026}");
    }

    fn items(ws: &[f32]) -> Vec<Item> {
        ws.iter().enumerate().map(|(i, w)| Item { id: i as u32, width: *w }).collect()
    }

    #[test]
    fn no_gap_places_everything() {
        let (l, r) = layout(1000.0, 10.0, &items(&[40.0, 60.0]), &items(&[30.0, 30.0]), None);
        assert_eq!(l.iter().map(|p| p.id).collect::<Vec<_>>(), vec![0, 1]);
        assert_eq!(l[1].x, 50.0);
        assert_eq!(r[0].x, 960.0);
        assert_eq!(r[1].x, 930.0);
    }

    #[test]
    fn left_items_hidden_before_notch() {
        let gap = Gap { left: 200.0, right: 400.0 };
        let (l, _) = layout(1000.0, 10.0, &items(&[60.0, 60.0, 60.0, 60.0]), &[], Some(gap));
        assert_eq!(l.len(), 3);
    }

    #[test]
    fn right_items_stop_at_notch() {
        let gap = Gap { left: 100.0, right: 900.0 };
        let (_, r) = layout(1000.0, 10.0, &[], &items(&[40.0, 40.0, 40.0]), Some(gap));
        assert_eq!(r.len(), 2);
    }

    #[test]
    fn hit_finds_item() {
        let (l, _) = layout(1000.0, 10.0, &items(&[40.0, 60.0]), &[], None);
        assert_eq!(hit(&l, 15.0), Some(0));
        assert_eq!(hit(&l, 60.0), Some(1));
        assert_eq!(hit(&l, 500.0), None);
    }

    #[test]
    fn bar_height_matches_notch_when_present() {
        assert_eq!(bar_height(1.25, Some(32.0)), 40.0);
        assert_eq!(bar_height(1.0, None), 26.0);
    }
}
