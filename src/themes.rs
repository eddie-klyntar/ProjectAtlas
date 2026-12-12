use eframe::egui::Color32;
use serde::{Deserialize, Serialize};
#[derive(Debug,Clone,Copy,PartialEq,Eq,Hash,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum ThemeId{
 CarbonNight,
 ArcticLight,
 TerminalPhosphor,
 EmberForge,
 DeepCurrent,
 PaperLedger,
 MineralSlate,
 VioletCircuit,
 SolarBrass,
 SignalRed,
 MidnightOrchid,
 VerdantGrove,
 OceanMist,
 DesertDusk,
 SakuraPaper,
 CobaltLab,
 CopperPatina,
 MonochromeStudio,
 RetroAmber,
 MossAndStone,
 RoyalIndigo,
 CrimsonArchive,
 SolarFlare,
 HighContrastDark,
 HighContrastLight,
}
impl ThemeId{pub const ALL:[Self;25]=[
 Self::CarbonNight,
 Self::ArcticLight,
 Self::TerminalPhosphor,
 Self::EmberForge,
 Self::DeepCurrent,
 Self::PaperLedger,
 Self::MineralSlate,
 Self::VioletCircuit,
 Self::SolarBrass,
 Self::SignalRed,
 Self::MidnightOrchid,
 Self::VerdantGrove,
 Self::OceanMist,
 Self::DesertDusk,
 Self::SakuraPaper,
 Self::CobaltLab,
 Self::CopperPatina,
 Self::MonochromeStudio,
 Self::RetroAmber,
 Self::MossAndStone,
 Self::RoyalIndigo,
 Self::CrimsonArchive,
 Self::SolarFlare,
 Self::HighContrastDark,
 Self::HighContrastLight,
];}
impl Default for ThemeId{fn default()->Self{Self::CarbonNight}}
#[derive(Debug,Clone,Copy)]
pub struct ThemePalette{
 pub name:&'static str,pub description:&'static str,pub is_dark:bool,
 pub background:Color32,pub sidebar:Color32,pub panel:Color32,pub panel_hi:Color32,pub border:Color32,
 pub text:Color32,pub muted:Color32,pub blue:Color32,pub cyan:Color32,pub green:Color32,pub amber:Color32,pub purple:Color32,pub red:Color32,
 pub extreme_bg:Color32,pub hover:Color32,pub selection:Color32,chart_colors:[Color32;8],
}
impl ThemePalette {
    pub fn chart_color(self, index: usize) -> Color32 {
        ensure_contrast(self.chart_colors[index % self.chart_colors.len()], self.panel, 3.0)
    }

    /// Returns an accent shade that remains readable when used as small text on a surface.
    pub fn readable_accent(self, accent: Color32, surface: Color32) -> Color32 {
        ensure_contrast(accent, surface, 4.5)
    }

    /// Keeps badge labels readable over their tinted fill on normal and raised panels.
    pub fn readable_tag_accent(self, accent: Color32) -> Color32 {
        let alpha = 25.0 / 255.0;
        let backgrounds = [
            mix_towards(self.panel, accent, alpha),
            mix_towards(self.panel_hi, accent, alpha),
        ];
        ensure_contrast_on_all(accent, &backgrounds, 4.5)
    }

    /// Picks black or white label text according to the accent's actual luminance.
    pub fn accent_text(self, accent: Color32) -> Color32 {
        let channel = |value: u8| {
            let value = value as f64 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        let luminance = 0.2126 * channel(accent.r())
            + 0.7152 * channel(accent.g())
            + 0.0722 * channel(accent.b());
        let white_contrast = 1.05 / (luminance + 0.05);
        let black_contrast = (luminance + 0.05) / 0.05;
        if white_contrast >= black_contrast {
            Color32::WHITE
        } else {
            Color32::BLACK
        }
    }
}
fn luminance(color: Color32) -> f64 {
    let channel = |value: u8| {
        let value = value as f64 / 255.0;
        if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

fn contrast_ratio(foreground: Color32, background: Color32) -> f64 {
    let (a, b) = (luminance(foreground), luminance(background));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn mix_towards(color: Color32, target: Color32, amount: f64) -> Color32 {
    let mix = |from: u8, to: u8| {
        (from as f64 + (to as f64 - from as f64) * amount)
            .round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(mix(color.r(), target.r()), mix(color.g(), target.g()), mix(color.b(), target.b()))
}

fn ensure_contrast(foreground: Color32, background: Color32, minimum: f64) -> Color32 {
    ensure_contrast_on_all(foreground, &[background], minimum)
}

fn ensure_contrast_on_all(
    foreground: Color32,
    backgrounds: &[Color32],
    minimum: f64,
) -> Color32 {
    if backgrounds.iter().all(|background| contrast_ratio(foreground, *background) >= minimum) {
        return foreground;
    }
    let mut best: Option<(f64, Color32)> = None;
    for target in [Color32::BLACK, Color32::WHITE] {
        if !backgrounds.iter().all(|background| contrast_ratio(target, *background) >= minimum) {
            continue;
        }
        let mut low = 0.0;
        let mut high = 1.0;
        for _ in 0..24 {
            let middle = (low + high) / 2.0;
            let candidate = mix_towards(foreground, target, middle);
            if backgrounds.iter().all(|background| contrast_ratio(candidate, *background) >= minimum) {
                high = middle;
            } else {
                low = middle;
            }
        }
        let candidate = mix_towards(foreground, target, high);
        if best.is_none_or(|(best_amount, _)| high < best_amount) {
            best = Some((high, candidate));
        }
    }
    best.map(|(_, color)| color).unwrap_or(Color32::WHITE)
}

#[derive(Clone,Copy)]struct ThemeDefinition{id:ThemeId,name:&'static str,description:&'static str,is_dark:bool,colors:[u32;18]}
const DEFINITIONS:[ThemeDefinition;25]=[
 ThemeDefinition{id:ThemeId::CarbonNight,name:"Carbon Night",description:"Graphite surfaces, off-white text and electric teal.",is_dark:true,colors:[0x0B101A,0x0F1724,0x162030,0x1F2D41,0x303F55,0xE6EDF7,0xA9B8CC,0x57A4FF,0x3ACCD0,0x51C599,0xEBB15B,0xAA84FF,0xEB6F7B,0x080C13,0x29394E,0x274B70,0x72BAE8,0xD28BC0]},
 ThemeDefinition{id:ThemeId::ArcticLight,name:"Arctic Light",description:"Cool white surfaces, navy text and glacial blue.",is_dark:false,colors:[0xF1F6FB,0xE8EFF7,0xFDFEFF,0xE4EDF6,0xC2D1E1,0x192A3B,0x526579,0x285EA8,0x147F8A,0x207B59,0x94600D,0x6C4B9D,0xB43D4D,0xD9E5F1,0xDCE8F4,0xC6D8EE,0x4F8BC8,0xB36B87]},
 ThemeDefinition{id:ThemeId::TerminalPhosphor,name:"Terminal Phosphor",description:"Near-black surfaces, phosphor green and limited amber.",is_dark:true,colors:[0x07140D,0x0B1C12,0x11271A,0x183725,0x355342,0xE2F3E6,0x91B49B,0x8FCF71,0x6BE38D,0x68C98D,0xE3B75A,0xB1D184,0xE77B75,0x040B07,0x203D2B,0x244E32,0x75B7A0,0xD28E58]},
 ThemeDefinition{id:ThemeId::EmberForge,name:"Ember Forge",description:"Warm charcoal, copper and molten-orange accents.",is_dark:true,colors:[0x17100E,0x211713,0x2C1D18,0x3A2921,0x584033,0xF5E5D8,0xBFA18E,0xE28A58,0xF2AE66,0x8CC49C,0xE9B35E,0xC18BE1,0xE56F68,0x100A09,0x4A3025,0x65402D,0x7EB8C0,0xD77DA6]},
 ThemeDefinition{id:ThemeId::DeepCurrent,name:"Deep Current",description:"Midnight blue, ocean cyan and cool steel-blue tones.",is_dark:true,colors:[0x081521,0x0C2030,0x122B3E,0x1A3A50,0x31566C,0xE1EDF5,0x9CB7C8,0x66A8E8,0x43C8D8,0x57C7A3,0xE8B76A,0x9C9BEA,0xE27683,0x050D15,0x203F53,0x285A73,0x76C3D1,0xC28BCB]},
 ThemeDefinition{id:ThemeId::PaperLedger,name:"Paper Ledger",description:"Ivory paper, ink-like text and archival red and blue.",is_dark:false,colors:[0xF2EBDD,0xE8DECC,0xFBF7EF,0xE9DFC9,0xC8BBA4,0x29291F,0x665F50,0x355F9B,0x347C79,0x47764F,0x936B2F,0x765D93,0xA34C49,0xDED2BC,0xE4DAC9,0xD8C9AE,0x5D8FAF,0xB56A71]},
 ThemeDefinition{id:ThemeId::MineralSlate,name:"Mineral Slate",description:"Stone and blue-grey surfaces with mineral green accents.",is_dark:false,colors:[0xE9EEF0,0xE1E8EB,0xF8FAFA,0xE3EAEC,0xB9C8CD,0x24343B,0x52666D,0x386C8E,0x357C7B,0x4C765F,0x8A662C,0x705D91,0xA54F57,0xD2DEE1,0xDCE7E9,0xCADBDF,0x6A9AA4,0xB77B82]},
 ThemeDefinition{id:ThemeId::VioletCircuit,name:"Violet Circuit",description:"Deep indigo and plum with electric violet and lilac.",is_dark:true,colors:[0x100D1F,0x19152C,0x221C3A,0x30284D,0x4B416B,0xEEE9FF,0xB8ACD4,0x9A83F5,0xC28BFF,0x72CBA4,0xE9B45D,0xCE91EF,0xF07B9A,0x090716,0x382E58,0x493A79,0x7BC9DE,0xD88BA9]},
 ThemeDefinition{id:ThemeId::SolarBrass,name:"Solar Brass",description:"Light sand, pale gold, dark bronze and brass accents.",is_dark:false,colors:[0xF5EBD5,0xEDE1C7,0xFBF5E8,0xEDE0BE,0xCBB78C,0x342B1B,0x6F624B,0x8A6422,0x98733B,0x54724A,0x95610F,0x78618C,0xA24843,0xE2D4B8,0xE6D9BC,0xD6C69E,0x7191AA,0xB07B67]},
 ThemeDefinition{id:ThemeId::SignalRed,name:"Signal Red",description:"Neutral black and white foundations with signal-red emphasis.",is_dark:true,colors:[0x101012,0x19191C,0x242428,0x303036,0x4A4A52,0xF3F3F4,0xB9B9C2,0xE4545D,0xF08A8D,0x75C39B,0xE7B15C,0xB6A0E8,0xF07373,0x080809,0x39393F,0x5A292D,0x8FA2C8,0xC89D6C]},
 ThemeDefinition{id:ThemeId::MidnightOrchid,name:"Midnight Orchid",description:"Dark plum, muted violet, lavender and soft silver.",is_dark:true,colors:[0x17101F,0x211728,0x2D1D36,0x3C2948,0x594164,0xF3EAF7,0xBFAAC8,0xB18BE2,0xD59CE8,0x7BC5A1,0xE4B86B,0xC6A0F0,0xE97D9C,0x0C0811,0x403047,0x553768,0x80B6D6,0xD18CBE]},
 ThemeDefinition{id:ThemeId::VerdantGrove,name:"Verdant Grove",description:"Forest green, moss, muted sage and warm cream.",is_dark:true,colors:[0x101A15,0x17261D,0x1E3025,0x2A4032,0x435D4B,0xE6F0E7,0xA9BDAA,0xA5C77A,0x84C7A0,0x76BF84,0xDDB56A,0xB5C28A,0xDB7774,0x0A100C,0x344B3B,0x3C5A46,0x82BEB8,0xD49A69]},
 ThemeDefinition{id:ThemeId::OceanMist,name:"Ocean Mist",description:"Pale blue-grey, deep teal and soft aqua.",is_dark:false,colors:[0xEAF3F4,0xE1ECEE,0xF8FCFC,0xE0ECEE,0xB8CDD0,0x20383B,0x536E72,0x286B9A,0x247F87,0x3F7D5C,0x936B2C,0x6E6595,0xA84D59,0xD3E3E5,0xDAE9EB,0xC1DADD,0x5C9DB3,0xB77890]},
 ThemeDefinition{id:ThemeId::DesertDusk,name:"Desert Dusk",description:"Sandstone, burnt terracotta, umber and dusty rose.",is_dark:true,colors:[0x201713,0x2B1E18,0x382720,0x49352C,0x654B3E,0xF4E7DB,0xC4A996,0xD48B65,0xD9A17B,0x91B18A,0xE6B45F,0xB69AD1,0xE47C72,0x120D0A,0x503A30,0x684A3A,0x7DB7BA,0xD0879B]},
 ThemeDefinition{id:ThemeId::SakuraPaper,name:"Sakura Paper",description:"Blush-white surfaces, cherry blossom, dark plum and charcoal.",is_dark:false,colors:[0xF8EEF0,0xF0E3E6,0xFFFAFB,0xF1E6E9,0xD7C1C8,0x38262D,0x765C65,0x8F5069,0xA95377,0x4D7B62,0x94642F,0x735C91,0xA74759,0xE8D5DC,0xF0E0E5,0xE3C9D2,0x6B9FBC,0xC0809E]},
 ThemeDefinition{id:ThemeId::CobaltLab,name:"Cobalt Lab",description:"Technical navy, vivid cobalt, ice blue and clean white.",is_dark:true,colors:[0x0D1424,0x141E33,0x1B2942,0x263956,0x3B5678,0xE5EEFF,0xA8BCD9,0x5E93F5,0x62C6EB,0x62C79B,0xE7B65F,0xA99AF2,0xEB7785,0x080D18,0x2D4162,0x35517B,0x7FC4DC,0xC18ED6]},
 ThemeDefinition{id:ThemeId::CopperPatina,name:"Copper Patina",description:"Oxidised teal, dark bronze, copper and muted turquoise.",is_dark:true,colors:[0x111B1A,0x192725,0x20332F,0x2D4540,0x46645D,0xE3F0EC,0xA6C2B9,0x6FAFA3,0x7CC6B5,0x8FC39A,0xD9A65F,0xB49BDD,0xE27B78,0x09100F,0x354F48,0x3D6258,0x75BFCB,0xD08E69]},
 ThemeDefinition{id:ThemeId::MonochromeStudio,name:"Monochrome Studio",description:"Black, white and balanced greys with minimal colour noise.",is_dark:true,colors:[0x101010,0x181818,0x222222,0x2D2D2D,0x454545,0xF0F0F0,0xB8B8B8,0xD0D0D0,0xE0E0E0,0xA5C8B0,0xD4B66A,0xB5A9CF,0xE58A8A,0x050505,0x383838,0x4A4A4A,0xA7B5C8,0x9DB8A6]},
 ThemeDefinition{id:ThemeId::RetroAmber,name:"Retro Amber",description:"Brown-black foundations, amber signals and warm cream.",is_dark:true,colors:[0x1B140B,0x261C0E,0x33240F,0x443014,0x64471E,0xF5E8C9,0xC5B080,0xE2AE4F,0xE8C36E,0x9BB77C,0xE3B04D,0xC4A0D8,0xD97863,0x100C06,0x4D3717,0x66491E,0x82AFC2,0xC89374]},
 ThemeDefinition{id:ThemeId::MossAndStone,name:"Moss & Stone",description:"Warm stone, olive, muted moss and parchment.",is_dark:false,colors:[0xF0F0E8,0xE7E7DC,0xFAFAF3,0xE9E9DB,0xC9C9B8,0x303427,0x686C58,0x596B3A,0x6E8460,0x55764B,0x92702D,0x75658D,0xA24D4D,0xDCDCCB,0xE2E2D3,0xCDD3B4,0x7797A0,0xB78172]},
 ThemeDefinition{id:ThemeId::RoyalIndigo,name:"Royal Indigo",description:"Rich indigo, cool lilac, pale silver and deep blue.",is_dark:true,colors:[0x111126,0x191936,0x222246,0x302F5D,0x4B4A7B,0xECEBFF,0xB5B4D7,0x8D8CEB,0xAAA5F5,0x72C5A2,0xE8B45C,0xC4A0F0,0xEF7E91,0x09091B,0x3C3B6A,0x4B4A85,0x7EB5D9,0xD197C2]},
 ThemeDefinition{id:ThemeId::CrimsonArchive,name:"Crimson Archive",description:"Warm ivory, ink, burgundy and archival crimson.",is_dark:false,colors:[0xF2E9E6,0xE9DEDA,0xFCF8F6,0xEADBD7,0xCCB8B1,0x382523,0x705752,0x8B3F4B,0xA34F60,0x55765A,0x91612B,0x765B91,0xA83F49,0xDFD0CA,0xE6D8D3,0xD5BFC0,0x6E91B5,0xB9828C]},
 ThemeDefinition{id:ThemeId::SolarFlare,name:"Solar Flare",description:"Dark slate, solar yellow, orange and warm white.",is_dark:true,colors:[0x1A1911,0x242217,0x302E1B,0x423D22,0x625C32,0xF5F0D7,0xC6C09A,0xE5B93B,0xF2D65C,0x8EC58F,0xE6B64D,0xC5A0E8,0xE97872,0x100F0A,0x4B4527,0x625A2D,0x7DBFC0,0xD29A6A]},
 ThemeDefinition{id:ThemeId::HighContrastDark,name:"High Contrast Dark",description:"Near-black surfaces, bright text and yellow focus signals.",is_dark:true,colors:[0x000000,0x050505,0x101010,0x1C1C1C,0x595959,0xFFFFFF,0xD0D0D0,0x66B2FF,0xFFFF66,0x66FF99,0xFFD966,0xD6A3FF,0xFF7777,0x000000,0x333333,0x404040,0x66CCFF,0xFF99CC]},
 ThemeDefinition{id:ThemeId::HighContrastLight,name:"High Contrast Light",description:"White surfaces, black text and strongly separated states.",is_dark:false,colors:[0xFFFFFF,0xF4F4F4,0xFFFFFF,0xEAEAEA,0x555555,0x000000,0x3D3D3D,0x003A8C,0x006B70,0x176B3A,0x875000,0x5A347C,0xA00020,0xDADADA,0xE4E4E4,0xC9D8F0,0x1B75BC,0xB0005A]},
];
fn rgb(v:u32)->Color32{Color32::from_rgb(((v>>16)&255)as u8,((v>>8)&255)as u8,(v&255)as u8)}
pub fn theme_palette(id:ThemeId)->ThemePalette{let d=DEFINITIONS.iter().find(|x|x.id==id).copied().unwrap_or(DEFINITIONS[0]);let c=d.colors;
 ThemePalette{name:d.name,description:d.description,is_dark:d.is_dark,background:rgb(c[0]),sidebar:rgb(c[1]),panel:rgb(c[2]),panel_hi:rgb(c[3]),border:rgb(c[4]),text:rgb(c[5]),muted:rgb(c[6]),blue:rgb(c[7]),cyan:rgb(c[8]),green:rgb(c[9]),amber:rgb(c[10]),purple:rgb(c[11]),red:rgb(c[12]),extreme_bg:rgb(c[13]),hover:rgb(c[14]),selection:rgb(c[15]),chart_colors:[rgb(c[7]),rgb(c[8]),rgb(c[9]),rgb(c[11]),rgb(c[10]),rgb(c[12]),rgb(c[16]),rgb(c[17])]}
}
#[cfg(test)]mod tests{use super::*;
 fn lum(c:Color32)->f64{let ch=|v:u8|{let v=v as f64/255.0;if v<=0.04045{v/12.92}else{((v+0.055)/1.055).powf(2.4)}};0.2126*ch(c.r())+0.7152*ch(c.g())+0.0722*ch(c.b())}
 fn contrast(a:Color32,b:Color32)->f64{let(a,b)=(lum(a),lum(b));(a.max(b)+0.05)/(a.min(b)+0.05)}
 #[test]fn catalogue_is_complete_and_unique(){assert_eq!(ThemeId::ALL.len(),25);let names:std::collections::HashSet<&str>=ThemeId::ALL.iter().map(|i|theme_palette(*i).name).collect();assert_eq!(names.len(),25);for id in ThemeId::ALL{assert!(!theme_palette(id).description.is_empty());}}
 #[test]
 fn text_and_muted_contrast_floors_hold_across_all_surfaces() {
  for id in ThemeId::ALL {
   let p = theme_palette(id);
   for (surface, background) in [
    ("background", p.background),
    ("sidebar", p.sidebar),
    ("panel", p.panel),
    ("raised panel", p.panel_hi),
    ("hover", p.hover),
    ("selection", p.selection),
   ] {
    assert!(
     contrast(p.text, background) >= 4.5,
     "{} text contrast on {}",
     p.name,
     surface
    );
   }
   for (surface, background) in [
    ("background", p.background),
    ("sidebar", p.sidebar),
    ("panel", p.panel),
    ("raised panel", p.panel_hi),
    ("hover", p.hover),
    ("selection", p.selection),
   ] {
    assert!(
     contrast(p.muted, background) >= 3.0,
     "{} muted-text contrast on {}",
     p.name,
     surface
    );
   }
  }
 }
 #[test]fn accent_button_foregrounds_keep_primary_and_danger_actions_legible(){
  for id in ThemeId::ALL {
   let palette=theme_palette(id);
   assert!(contrast(palette.accent_text(palette.blue),palette.blue)>=4.5,"{} primary-button text",palette.name);
   assert!(contrast(palette.accent_text(palette.red),palette.red)>=4.5,"{} danger-button text",palette.name);
  }
 }
 #[test]
 fn semantic_accent_text_and_chart_series_meet_surface_contrast_floors() {
  for id in ThemeId::ALL {
   let palette = theme_palette(id);
   for accent in [palette.blue, palette.cyan, palette.green, palette.amber, palette.purple, palette.red] {
    for surface in [palette.background, palette.sidebar, palette.panel, palette.panel_hi] {
     let readable = palette.readable_accent(accent, surface);
     assert!(contrast(readable, surface) >= 4.5, "{} accent text contrast", palette.name);
    }
   }
   for index in 0..8 {
    assert!(contrast(palette.chart_color(index), palette.panel) >= 3.0,
      "{} chart series {} contrast", palette.name, index);
   }
  }
 }
 #[test]
 fn badge_text_remains_legible_on_tinted_normal_and_raised_panels() {
  for id in ThemeId::ALL {
   let palette = theme_palette(id);
   for accent in [palette.blue, palette.cyan, palette.green, palette.amber, palette.purple, palette.red] {
    let foreground = palette.readable_tag_accent(accent);
    for surface in [palette.panel, palette.panel_hi] {
     let tinted = mix_towards(surface, accent, 25.0 / 255.0);
     assert!(
      contrast(foreground, tinted) >= 4.5,
      "{} badge text contrast",
      palette.name,
     );
    }
   }
  }
 }
 #[test]fn ids_round_trip_in_json(){for id in ThemeId::ALL{let j=serde_json::to_string(&id).unwrap();assert_eq!(serde_json::from_str::<ThemeId>(&j).unwrap(),id);}}
}
