use eframe::egui::{
    self, FontData, FontDefinitions, FontFamily, FontId, TextStyle,
};
use fontique::{
    Collection, CollectionOptions, FontStyle, FontWeight, FontWidth, SourceCache,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontRole {
    Display,
    Heading,
    Body,
    Interface,
    Metrics,
    Code,
    Language,
}

impl FontRole {
    pub const ALL: [Self; 7] = [
        Self::Display,
        Self::Heading,
        Self::Body,
        Self::Interface,
        Self::Metrics,
        Self::Code,
        Self::Language,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Display => "Display / Welcome hero",
            Self::Heading => "Page headings",
            Self::Body => "Body copy",
            Self::Interface => "Navigation & controls",
            Self::Metrics => "Metrics & numeric data",
            Self::Code => "Code, paths & identifiers",
            Self::Language => "Language names & technology labels",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Display => "Expressive large type for the welcome hero and major product statements.",
            Self::Heading => "Clear hierarchy for page titles, section headings and feature names.",
            Self::Body => "Comfortable long-form reading, explanatory copy and documentation.",
            Self::Interface => "Compact but legible navigation, buttons, filters and settings.",
            Self::Metrics => "Distinctive, highly legible numerals for project counts and code volume.",
            Self::Code => "Monospaced paths, identifiers, snippets and technical readouts.",
            Self::Language => "A consistent identity for language and framework names.",
        }
    }

    pub fn family_key(self) -> &'static str {
        match self {
            Self::Display => "projectatlas-display",
            Self::Heading => "projectatlas-heading",
            Self::Body => "projectatlas-body",
            Self::Interface => "projectatlas-interface",
            Self::Metrics => "projectatlas-metrics",
            Self::Code => "projectatlas-code",
            Self::Language => "projectatlas-language",
        }
    }

    pub fn weight(self, config: &TypographyConfig) -> u16 {
        match self {
            Self::Display => config.display_weight,
            Self::Heading => config.heading_weight,
            Self::Body => config.body_weight,
            Self::Interface => config.interface_weight,
            Self::Metrics => config.metrics_weight,
            Self::Code => config.code_weight,
            Self::Language => config.language_weight,
        }
    }

    pub fn set_weight(self, config: &mut TypographyConfig, weight: u16) {
        let weight = weight.clamp(100, 900);
        match self {
            Self::Display => config.display_weight = weight,
            Self::Heading => config.heading_weight = weight,
            Self::Body => config.body_weight = weight,
            Self::Interface => config.interface_weight = weight,
            Self::Metrics => config.metrics_weight = weight,
            Self::Code => config.code_weight = weight,
            Self::Language => config.language_weight = weight,
        }
    }

    pub fn size(self, config: &TypographyConfig) -> f32 {
        match self {
            Self::Display => config.display_size,
            Self::Heading => config.heading_size,
            Self::Body => config.body_size,
            Self::Interface => config.interface_size,
            Self::Metrics => config.metrics_size,
            Self::Code => config.code_size,
            Self::Language => config.language_size,
        }
    }

    pub fn set_size(self, config: &mut TypographyConfig, size: f32) {
        let size = size.clamp(7.0, 64.0);
        match self {
            Self::Display => config.display_size = size,
            Self::Heading => config.heading_size = size,
            Self::Body => config.body_size = size,
            Self::Interface => config.interface_size = size,
            Self::Metrics => config.metrics_size = size,
            Self::Code => config.code_size = size,
            Self::Language => config.language_size = size,
        }
    }

    pub fn family<'a>(self, config: &'a TypographyConfig) -> &'a str {
        match self {
            Self::Display => &config.display_family,
            Self::Heading => &config.heading_family,
            Self::Body => &config.body_family,
            Self::Interface => &config.interface_family,
            Self::Metrics => &config.metrics_family,
            Self::Code => &config.code_family,
            Self::Language => &config.language_family,
        }
    }

    pub fn set_family(self, config: &mut TypographyConfig, family: String) {
        match self {
            Self::Display => config.display_family = family,
            Self::Heading => config.heading_family = family,
            Self::Body => config.body_family = family,
            Self::Interface => config.interface_family = family,
            Self::Metrics => config.metrics_family = family,
            Self::Code => config.code_family = family,
            Self::Language => config.language_family = family,
        }
    }

    pub fn font_id(self, config: &TypographyConfig, size: f32) -> FontId {
        FontId::new(
            size * config.scale.clamp(0.85, 1.25),
            FontFamily::Name(self.family_key().into()),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextEffect {
    #[default]
    SoftShadow,
    Outline,
    None,
}

impl TextEffect {
    pub const ALL: [Self; 3] = [Self::SoftShadow, Self::Outline, Self::None];

    pub fn label(self) -> &'static str {
        match self {
            Self::SoftShadow => "Soft shadow",
            Self::Outline => "Fine outline",
            Self::None => "Clean / no effect",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScriptRole {
    #[default]
    Devanagari,
    Arabic,
    Bengali,
    Tamil,
    Telugu,
    Gujarati,
    Gurmukhi,
    Japanese,
    Korean,
    Chinese,
    Hebrew,
    Cyrillic,
    Greek,
}

impl ScriptRole {
    pub const ALL: [Self; 13] = [
        Self::Devanagari,
        Self::Arabic,
        Self::Bengali,
        Self::Tamil,
        Self::Telugu,
        Self::Gujarati,
        Self::Gurmukhi,
        Self::Japanese,
        Self::Korean,
        Self::Chinese,
        Self::Hebrew,
        Self::Cyrillic,
        Self::Greek,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Devanagari => "Devanagari · Hindi / Marathi",
            Self::Arabic => "Arabic",
            Self::Bengali => "Bengali",
            Self::Tamil => "Tamil",
            Self::Telugu => "Telugu",
            Self::Gujarati => "Gujarati",
            Self::Gurmukhi => "Gurmukhi · Punjabi",
            Self::Japanese => "Japanese",
            Self::Korean => "Korean",
            Self::Chinese => "Chinese",
            Self::Hebrew => "Hebrew",
            Self::Cyrillic => "Cyrillic",
            Self::Greek => "Greek",
        }
    }

    pub fn family_key(self) -> &'static str {
        match self {
            Self::Devanagari => "projectatlas-script-devanagari",
            Self::Arabic => "projectatlas-script-arabic",
            Self::Bengali => "projectatlas-script-bengali",
            Self::Tamil => "projectatlas-script-tamil",
            Self::Telugu => "projectatlas-script-telugu",
            Self::Gujarati => "projectatlas-script-gujarati",
            Self::Gurmukhi => "projectatlas-script-gurmukhi",
            Self::Japanese => "projectatlas-script-japanese",
            Self::Korean => "projectatlas-script-korean",
            Self::Chinese => "projectatlas-script-chinese",
            Self::Hebrew => "projectatlas-script-hebrew",
            Self::Cyrillic => "projectatlas-script-cyrillic",
            Self::Greek => "projectatlas-script-greek",
        }
    }

    pub fn sample(self) -> &'static str {
        match self {
            Self::Devanagari => "अपना विकास संसार समझें",
            Self::Arabic => "اكتشف بنية مشاريعك",
            Self::Bengali => "আপনার উন্নয়ন জগৎ",
            Self::Tamil => "உங்கள் மென்பொருள் உலகம்",
            Self::Telugu => "మీ అభివృద్ధి ప్రపంచం",
            Self::Gujarati => "તમારા વિકાસ જગતને જાણો",
            Self::Gurmukhi => "ਆਪਣੇ ਵਿਕਾਸ ਸੰਸਾਰ ਨੂੰ ਜਾਣੋ",
            Self::Japanese => "開発環境をひとつの場所で",
            Self::Korean => "개발 환경을 한눈에",
            Self::Chinese => "一览您的开发工作空间",
            Self::Hebrew => "מפת סביבת הפיתוח שלך",
            Self::Cyrillic => "Исследуйте свои проекты",
            Self::Greek => "Χαρτογραφήστε το οικοσύστημά σας",
        }
    }

    pub fn font_id(self, size: f32, config: &TypographyConfig) -> FontId {
        FontId::new(
            size * config.scale.clamp(0.85, 1.25),
            FontFamily::Name(self.family_key().into()),
        )
    }

    pub fn family<'a>(self, config: &'a ScriptFontConfig) -> &'a str {
        match self {
            Self::Devanagari => &config.devanagari,
            Self::Arabic => &config.arabic,
            Self::Bengali => &config.bengali,
            Self::Tamil => &config.tamil,
            Self::Telugu => &config.telugu,
            Self::Gujarati => &config.gujarati,
            Self::Gurmukhi => &config.gurmukhi,
            Self::Japanese => &config.japanese,
            Self::Korean => &config.korean,
            Self::Chinese => &config.chinese,
            Self::Hebrew => &config.hebrew,
            Self::Cyrillic => &config.cyrillic,
            Self::Greek => &config.greek,
        }
    }

    pub fn set_family(self, config: &mut ScriptFontConfig, family: String) {
        match self {
            Self::Devanagari => config.devanagari = family,
            Self::Arabic => config.arabic = family,
            Self::Bengali => config.bengali = family,
            Self::Tamil => config.tamil = family,
            Self::Telugu => config.telugu = family,
            Self::Gujarati => config.gujarati = family,
            Self::Gurmukhi => config.gurmukhi = family,
            Self::Japanese => config.japanese = family,
            Self::Korean => config.korean = family,
            Self::Chinese => config.chinese = family,
            Self::Hebrew => config.hebrew = family,
            Self::Cyrillic => config.cyrillic = family,
            Self::Greek => config.greek = family,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ScriptFontConfig {
    pub devanagari: String,
    pub arabic: String,
    pub bengali: String,
    pub tamil: String,
    pub telugu: String,
    pub gujarati: String,
    pub gurmukhi: String,
    pub japanese: String,
    pub korean: String,
    pub chinese: String,
    pub hebrew: String,
    pub cyrillic: String,
    pub greek: String,
}

impl Default for ScriptFontConfig {
    fn default() -> Self {
        Self {
            devanagari: "Mangal".to_owned(),
            arabic: String::new(),
            bengali: String::new(),
            tamil: String::new(),
            telugu: String::new(),
            gujarati: String::new(),
            gurmukhi: String::new(),
            japanese: "Yu Gothic".to_owned(),
            korean: "Malgun Gothic".to_owned(),
            chinese: "NSimSun".to_owned(),
            hebrew: String::new(),
            cyrillic: String::new(),
            greek: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TypographyConfig {
    pub display_family: String,
    pub heading_family: String,
    pub body_family: String,
    pub interface_family: String,
    pub metrics_family: String,
    pub code_family: String,
    pub language_family: String,
    pub scripts: ScriptFontConfig,
    pub scale: f32,
    pub display_size: f32,
    pub heading_size: f32,
    pub body_size: f32,
    pub interface_size: f32,
    pub metrics_size: f32,
    pub code_size: f32,
    pub language_size: f32,
    pub display_weight: u16,
    pub heading_weight: u16,
    pub body_weight: u16,
    pub interface_weight: u16,
    pub metrics_weight: u16,
    pub code_weight: u16,
    pub language_weight: u16,
    pub heading_tracking: f32,
    pub metric_tracking: f32,
    pub title_effect: TextEffect,
    pub animate_welcome_text: bool,
}

impl Default for TypographyConfig {
    fn default() -> Self {
        Self {
            display_family: "Apparat".to_owned(),
            heading_family: "Apparat".to_owned(),
            body_family: "Manrope".to_owned(),
            interface_family: "Manrope".to_owned(),
            metrics_family: "Bahnschrift".to_owned(),
            code_family: "Cascadia Code".to_owned(),
            language_family: "Manrope".to_owned(),
            scripts: ScriptFontConfig::default(),
            scale: 1.0,
            display_size: 30.0,
            heading_size: 24.0,
            body_size: 13.0,
            interface_size: 12.0,
            metrics_size: 30.0,
            code_size: 12.0,
            language_size: 10.5,
            display_weight: 700,
            heading_weight: 600,
            body_weight: 400,
            interface_weight: 500,
            metrics_weight: 600,
            code_weight: 400,
            language_weight: 500,
            heading_tracking: 0.15,
            metric_tracking: 0.2,
            title_effect: TextEffect::SoftShadow,
            animate_welcome_text: true,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct TypographyApplyReport {
    pub loaded_roles: usize,
    pub loaded_scripts: usize,
    pub missing_families: Vec<String>,
}

pub struct FontCatalog {
    collection: Collection,
    source_cache: SourceCache,
    family_names: Vec<String>,
    loaded_faces: HashMap<(String, u16), (Vec<u8>, u32)>,
}

impl FontCatalog {
    pub fn new() -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        collection.load_system_fonts();
        let mut family_names = collection.family_names().map(str::to_owned).collect::<Vec<_>>();
        family_names.sort_by_key(|name| name.to_lowercase());
        family_names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));

        Self {
            collection,
            source_cache: SourceCache::new_shared(),
            family_names,
            loaded_faces: HashMap::new(),
        }
    }

    pub fn refresh(&mut self) {
        *self = Self::new();
    }

    pub fn family_names(&self) -> &[String] {
        &self.family_names
    }

    pub fn matching_families(&self, query: &str, limit: usize) -> Vec<String> {
        let query = query.trim().to_lowercase();
        self.family_names
            .iter()
            .filter(|name| query.is_empty() || name.to_lowercase().contains(&query))
            .take(limit)
            .cloned()
            .collect()
    }

    fn load_face(&mut self, family_name: &str, weight: u16) -> Option<(Vec<u8>, u32)> {
        let cache_key = (family_name.to_owned(), weight);
        if let Some(face) = self.loaded_faces.get(&cache_key) {
            return Some(face.clone());
        }

        let family = self.collection.family_by_name(family_name)?;
        let font = family.match_font(
            FontWidth::NORMAL,
            FontStyle::Normal,
            FontWeight::new(weight as f32),
            true,
        )?;
        let index = font.index();
        let blob = font.load(Some(&mut self.source_cache))?;
        let bytes = blob.as_ref().to_vec();
        let loaded = (bytes, index);
        self.loaded_faces.insert(cache_key, loaded.clone());
        Some(loaded)
    }
}

impl Default for FontCatalog {
    fn default() -> Self {
        Self::new()
    }
}

fn install_family(
    definitions: &mut FontDefinitions,
    catalog: &mut FontCatalog,
    family_name: &str,
    font_weight: u16,
    family_key: &str,
    fallback_family: &FontFamily,
    missing: &mut Vec<String>,
) -> bool {
    if family_name.trim().is_empty() {
        let fallbacks = definitions.families.get(fallback_family).cloned().unwrap_or_default();
        definitions.families.insert(
            FontFamily::Name(family_key.into()),
            fallbacks,
        );
        return false;
    }

    let Some((bytes, index)) = catalog.load_face(family_name, font_weight) else {
        missing.push(family_name.to_owned());
        let fallbacks = definitions.families.get(fallback_family).cloned().unwrap_or_default();
        definitions.families.insert(FontFamily::Name(family_key.into()), fallbacks);
        return false;
    };

    let font_data_key = format!("projectatlas-font-{family_key}");
    let mut font_data = FontData::from_owned(bytes);
    font_data.index = index;
    definitions.font_data.insert(font_data_key.clone(), Arc::new(font_data));

    let mut family_chain = vec![font_data_key];
    let fallbacks = definitions.families.get(fallback_family).cloned().unwrap_or_default();
    for fallback in fallbacks {
        if !family_chain.contains(&fallback) {
            family_chain.push(fallback);
        }
    }
    definitions.families.insert(FontFamily::Name(family_key.into()), family_chain);
    true
}

pub fn apply_typography(
    ctx: &egui::Context,
    config: &TypographyConfig,
    catalog: &mut FontCatalog,
) -> TypographyApplyReport {
    let mut definitions = FontDefinitions::default();
    let mut report = TypographyApplyReport::default();

    for role in FontRole::ALL {
        let loaded = install_family(
            &mut definitions,
            catalog,
            role.family(config),
            role.weight(config),
            role.family_key(),
            &FontFamily::Proportional,
            &mut report.missing_families,
        );
        report.loaded_roles += usize::from(loaded);
    }

    for script in ScriptRole::ALL {
        let loaded = install_family(
            &mut definitions,
            catalog,
            script.family(&config.scripts),
            400,
            script.family_key(),
            &FontFamily::Proportional,
            &mut report.missing_families,
        );
        report.loaded_scripts += usize::from(loaded);
    }

    let scale = config.scale.clamp(0.85, 1.25);
    ctx.set_fonts(definitions);
    ctx.global_style_mut(|style| {
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(config.interface_size * scale, FontFamily::Name(FontRole::Interface.family_key().into())),
        );
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(config.body_size * scale, FontFamily::Name(FontRole::Body.family_key().into())),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(config.interface_size * scale, FontFamily::Name(FontRole::Interface.family_key().into())),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(config.heading_size * scale, FontFamily::Name(FontRole::Heading.family_key().into())),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(config.code_size * scale, FontFamily::Name(FontRole::Code.family_key().into())),
        );
        style.text_styles.insert(
            TextStyle::Name("projectatlas-metric".into()),
            FontId::new(config.metrics_size * scale, FontFamily::Name(FontRole::Metrics.family_key().into())),
        );
        style.text_styles.insert(
            TextStyle::Name("projectatlas-language".into()),
            FontId::new(config.language_size * scale, FontFamily::Name(FontRole::Language.family_key().into())),
        );
        style.text_styles.insert(
            TextStyle::Name("projectatlas-caption".into()),
            FontId::new(config.interface_size * scale, FontFamily::Name(FontRole::Interface.family_key().into())),
        );
    });

    report.missing_families.sort();
    report.missing_families.dedup();
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_typography_assigns_distinct_semantic_roles() {
        let config = TypographyConfig::default();
        assert_eq!(config.display_family, "Apparat");
        assert_eq!(config.body_family, "Manrope");
        assert_eq!(config.code_family, "Cascadia Code");
        assert_eq!(config.display_weight, 700);
        assert_eq!(config.body_size, 13.0);
        assert_ne!(FontRole::Display.family_key(), FontRole::Body.family_key());
        assert_ne!(FontRole::Metrics.family_key(), FontRole::Code.family_key());
    }

    #[test]
    fn script_profiles_have_unique_font_families_and_previews() {
        let config = TypographyConfig::default();
        let keys = ScriptRole::ALL.iter().map(|role| role.family_key()).collect::<std::collections::HashSet<_>>();
        let samples = ScriptRole::ALL.iter().map(|role| role.sample()).collect::<std::collections::HashSet<_>>();
        assert_eq!(keys.len(), ScriptRole::ALL.len());
        assert_eq!(samples.len(), ScriptRole::ALL.len());
        assert_eq!(config.scripts.devanagari, "Mangal");
        assert_eq!(config.scripts.japanese, "Yu Gothic");
    }

    #[test]
    fn legacy_typography_configuration_is_backward_compatible() {
        let config: TypographyConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(config.scale, 1.0);
        assert_eq!(config.display_size, 30.0);
        assert_eq!(config.heading_weight, 600);
        assert!(config.animate_welcome_text);
        assert_eq!(config.title_effect, TextEffect::SoftShadow);
    }
}
