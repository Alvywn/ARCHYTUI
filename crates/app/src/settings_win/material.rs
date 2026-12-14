use super::*;
use nacre_core::{bundle::ThemePlan, material::MaterialParams, settings::Settings};
use nacre_ui::material::Appearance;

pub(super) enum Draft {
    Local {
        material: Option<MaterialParams>,
        accent: Option<u8>,
    },
    Import {
        bytes: Vec<u8>,
        plan: Box<ThemePlan>,
    },
}

impl Draft {
    fn settings(&self, mut current: Settings) -> Settings {
        match self {
            Self::Local { material, accent } => {
                if let Some(m) = material {
                    current.material = *m;
                }
                if let Some(a) = accent {
                    current.accent = *a;
                }
                current
            }
            Self::Import { plan, .. } => plan.settings,
        }
    }
}

fn style_name(style: SurfaceStyle) -> &'static str {
    prefs::tr(match style {
        SurfaceStyle::Glass => "Kaca",
        SurfaceStyle::FrostedPastel => "Frosted Pastel",
        SurfaceStyle::AcrylicThick => "Acrylic Tebal",
        SurfaceStyle::Glow => "Glow (Neon)",
        SurfaceStyle::Pixel => "Pixel (8-bit)",
    })
}

impl Win {
    fn preview_settings(&self) -> Settings {
        let current = prefs::get();
        self.draft.as_ref().map_or(current, |d| d.settings(current))
    }
    pub(super) fn select_material(&mut self, style: Option<SurfaceStyle>, accent: Option<u8>) {
        let Draft::Local {
            material,
            accent: palette,
        } = self.draft.get_or_insert(Draft::Local {
            material: None,
            accent: None,
        })
        else {
            return;
        };
        if let Some(style) = style {
            *material = Some(style.preset());
        }
        if let Some(accent) = accent {
            *palette = Some(accent);
        }
        self.render();
    }

    pub(super) fn material_rows(&self) -> Vec<RowDef> {
        let safe = prefs::safe_mode();
        let s = self.preview_settings();
        let mut rows = Vec::new();
        if safe {
            rows.push(RowDef::Note(
                prefs::tr("Mode aman memakai Kaca bawaan.").into(),
            ));
        }
        if let Some(Draft::Import { plan, .. }) = &self.draft {
            rows.push(RowDef::Note(
                prefs::tr("Tema impor: {count} nilai tampilan akan berubah.")
                    .replace("{count}", &plan.changed_settings.to_string()),
            ));
        } else {
            let options = [
                SurfaceStyle::Glass,
                SurfaceStyle::FrostedPastel,
                SurfaceStyle::AcrylicThick,
                SurfaceStyle::Glow,
                SurfaceStyle::Pixel,
            ];
            rows.push(RowDef::Radios(
                options
                    .map(|style| (style_name(style), Action::PreviewStyle(style)))
                    .to_vec(),
                options
                    .iter()
                    .position(|&style| style == s.material.style)
                    .unwrap_or(0),
            ));
            let selected = if s.accent == nacre_core::settings::ACCENT_MULTI {
                0
            } else {
                s.accent as usize + 1
            };
            rows.push(RowDef::Swatches(prefs::tr("Warna"), selected));
        }
        if safe {
            rows.push(RowDef::Note(format!(
                "{}: {}",
                prefs::tr("Gaya material"),
                style_name(s.material.style)
            )));
        } else {
            rows.push(RowDef::MaterialPreview);
        }
        if self.draft.is_some() {
            rows.push(RowDef::Pick(
                prefs::tr("Pratinjau"),
                prefs::tr("Terapkan").into(),
                Action::ApplyStyle,
            ));
            rows.push(RowDef::Pick(
                prefs::tr("Perubahan tertunda"),
                prefs::tr("Batal").into(),
                Action::CancelStyle,
            ));
        }
        if !matches!(self.draft, Some(Draft::Import { .. })) {
            rows.push(RowDef::Pick(
                prefs::tr("Gaya bawaan"),
                prefs::tr("Kembali ke bawaan").into(),
                Action::DefaultStyle,
            ));
        }
        rows
    }

    pub(super) fn draw_material_preview(
        &mut self,
        parent: &ContainerVisual,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) {
        let s = self.preview_settings();
        let look = nacre_core::settings::look(&s, sys::apps_dark(), s.dock_material);
        let a = Appearance {
            material: s.material,
            accent: prefs::resolve_accent(s.accent),
            solid: sys::high_contrast()
                || !sys::conditions().transparency
                || crate::gamemode::is_active(),
        };
        let d = self.dpi;
        let legacy = prefs::apply(
            nacre_ui::glass::GlassParams::dark((width, height - 30. * d), 12. * d),
            &look,
        );
        let create = || -> windows_core::Result<_> {
            let group = self.comp.CreateContainerVisual()?;
            let panel = nacre_ui::material::preview_panel(&self.comp, &group, a, legacy)?;
            panel.set_scale(d)?;
            panel.set_rect(x, y + 5. * d, width, height - 30. * d)?;
            parent.Children()?.InsertAtTop(&group)?;
            Ok(panel)
        };
        let Ok(panel) = create() else {
            self.text(
                parent,
                prefs::tr("Pratinjau tidak tersedia."),
                x,
                y + 12. * d,
                13.,
                500,
                look.fg,
                1.,
                0,
            );
            return;
        };
        self.sample_panel = Some(panel);
        let dark = look.solid[1..].iter().map(|&v| u16::from(v)).sum::<u16>() < 384;
        let colors = a.colors(dark);
        let glass = s.material.style == SurfaceStyle::Glass;
        let text = if glass { look.fg } else { colors.text };
        let sample = format!(
            "{}  ·  {}",
            style_name(s.material.style),
            prefs::tr("Pratinjau")
        );
        let face = if s.material.style == SurfaceStyle::Pixel && !a.solid {
            nacre_platform::text::pixel_face(s.material.font)
        } else {
            nacre_platform::text::standard_face()
        };
        let chip = 16. * d;
        let edge = if glass { look.fg } else { colors.outline };
        self.rect(
            parent,
            x + width - chip - 14. * d,
            y + 16. * d,
            chip,
            chip,
            chip / 2.,
            col(edge, 255),
        );
        self.rect(
            parent,
            x + width - chip - 13. * d,
            y + 17. * d,
            chip - 2. * d,
            chip - 2. * d,
            chip / 2. - d,
            col(a.accent, 255),
        );
        let style = Style {
            px: (14. * d).round() as i32,
            weight: 600,
        };
        let w = (width - 32. * d).max(1.) as i32;
        let h = (24. * d).round() as i32;
        if let Some(bitmap) = render_face(&sample, &style, face, w, h) {
            if let Ok(surface) =
                self.gfx
                    .surface_from_bgra(bitmap.w, bitmap.h, &recolor(&bitmap, text))
            {
                self.sprite(
                    parent,
                    &surface,
                    x + 16. * d,
                    y + 17. * d,
                    bitmap.w as f32,
                    bitmap.h as f32,
                );
            }
        }
        if !glass && colors.corrected {
            self.text(
                parent,
                prefs::tr("Warna disesuaikan agar kontras terbaca."),
                x,
                y + height - 20. * d,
                11.,
                500,
                prefs::look(Role::Themed).fg,
                1.,
                0,
            );
        }
    }
}

pub(super) fn apply(hwnd: HWND) {
    let Some(draft) = with_win(|w| w.draft.take()).flatten() else {
        return;
    };
    let ok = match &draft {
        Draft::Import { bytes, .. } => crate::appearance_bundle::apply_theme(hwnd, bytes),
        Draft::Local { .. } => {
            let settings = draft.settings(prefs::get());
            crate::appearance_bundle::apply_material(hwnd, settings.material, settings.accent)
        }
    };
    with_win(|w| {
        if !ok {
            w.draft = Some(draft);
        }
        w.render();
    });
}
