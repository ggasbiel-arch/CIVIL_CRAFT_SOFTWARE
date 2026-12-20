//! Embedded plan images. Saved projects contain the oriented preview, never a file path.
use crate::kit::{Part, Shape};
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{io::Cursor, sync::Arc};

const INPUT_LIMIT: usize = 16 * 1024 * 1024;
const PREVIEW_SIDE: u32 = 1024;
const PIXEL_LIMIT: u64 = 16 * 1024 * 1024;
const PREVIEW_STORAGE_LIMIT: usize = 5 * 1024 * 1024;
const UNREADABLE: &str =
    "Não foi possível abrir a figura. Confira o formato e o tamanho da imagem.";

#[derive(Clone, PartialEq, Eq)]
pub struct Figure {
    size: [usize; 2],
    rgba: Arc<[u8]>,
}

impl std::fmt::Debug for Figure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Figure")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl Figure {
    pub fn from_bytes(data: &[u8]) -> Result<Self, String> {
        if data.len() > INPUT_LIMIT {
            return Err("Escolha uma figura de até 16 MiB.".into());
        }
        match image::guess_format(data) {
            Ok(
                fmt @ (ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Bmp | ImageFormat::Tiff),
            ) => Self::decode(data, fmt, 8192),
            _ => Err("Escolha uma imagem PNG, JPEG, BMP ou TIFF.".into()),
        }
    }

    fn decode(data: &[u8], format: ImageFormat, max_side: u32) -> Result<Self, String> {
        let mut reader = ImageReader::with_format(Cursor::new(data), format);
        let mut limits = Limits::default();
        limits.max_image_width = Some(max_side);
        limits.max_image_height = Some(max_side);
        limits.max_alloc = Some(96 * 1024 * 1024);
        reader.limits(limits);
        let mut decoder = reader.into_decoder().map_err(|_| UNREADABLE)?;
        let (w, h) = decoder.dimensions();
        if w == 0
            || h == 0
            || u64::from(w) * u64::from(h) > PIXEL_LIMIT
            || decoder.total_bytes() > 64 * 1024 * 1024
        {
            return Err(
                "Reduza a resolução da imagem para até 16 megapixels e 64 MiB descompactados."
                    .into(),
            );
        }
        let orientation = decoder.orientation().ok();
        let mut image = DynamicImage::from_decoder(decoder).map_err(|_| UNREADABLE)?;
        if w.max(h) > PREVIEW_SIDE {
            image = image.thumbnail(PREVIEW_SIDE, PREVIEW_SIDE);
        }
        if let Some(o) = orientation {
            image.apply_orientation(o);
        }
        Ok(Self {
            size: [image.width() as usize, image.height() as usize],
            rgba: image.into_rgba8().into_raw().into(),
        })
    }

    /// Top row first, straight alpha as used by ColorImage::from_rgba_unmultiplied.
    pub fn pixels(&self) -> (&[u8], [usize; 2]) {
        (&self.rgba, self.size)
    }

    /// The rendering layer paints the texture inside these world-space boundaries.
    pub fn shape(&self, p: &Part) -> Result<Shape, String> {
        let &[a, b] = p.points.as_slice() else {
            return Err("Marque dois cantos da figura.".into());
        };
        if (0..2).any(|k| !(a[k] - b[k]).is_finite() || (a[k] - b[k]).abs() < 1e-5) {
            return Err("Defina uma área com largura e altura para a figura.".into());
        }
        let x = [b[0], a[1]];
        let y = [a[0], b[1]];
        Ok(Shape {
            lines: vec![[a, x], [x, b], [b, y], [y, a]],
            ..Default::default()
        })
    }
}

// Encode once per save. Clones for undo/redo share the decoded pixel storage.
#[derive(Serialize, Deserialize)]
struct EmbeddedPng {
    png_hex: String,
}
impl Serialize for Figure {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(
                &self.rgba,
                self.size[0] as u32,
                self.size[1] as u32,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(serde::ser::Error::custom)?;
        if png.len() > PREVIEW_STORAGE_LIMIT {
            return Err(serde::ser::Error::custom(
                "Figura excede o limite de armazenamento.",
            ));
        }
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let mut png_hex = String::with_capacity(png.len() * 2);
        for b in png {
            png_hex.push(DIGITS[(b >> 4) as usize] as char);
            png_hex.push(DIGITS[(b & 15) as usize] as char);
        }
        EmbeddedPng { png_hex }.serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for Figure {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let EmbeddedPng { png_hex } = EmbeddedPng::deserialize(deserializer)?;
        if !png_hex.len().is_multiple_of(2) || png_hex.len() > 2 * PREVIEW_STORAGE_LIMIT {
            return Err(D::Error::custom("Tamanho de figura inválido."));
        }
        let mut png = Vec::with_capacity(png_hex.len() / 2);
        for &[a, b] in png_hex.as_bytes().as_chunks::<2>().0 {
            let nibble = |v: u8| {
                char::from(v)
                    .to_digit(16)
                    .ok_or_else(|| D::Error::custom("Dados da figura inválidos."))
            };
            png.push(((nibble(a)? << 4) | nibble(b)?) as u8);
        }
        Self::decode(&png, ImageFormat::Png, PREVIEW_SIDE).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(image: &DynamicImage, fmt: ImageFormat) -> Vec<u8> {
        let mut buffer = Cursor::new(Vec::new());
        image.write_to(&mut buffer, fmt).unwrap();
        buffer.into_inner()
    }

    #[test]
    fn embedded_rgba_roundtrips_and_keeps_transparency() {
        let sample = image::RgbaImage::from_raw(2, 1, vec![255, 90, 82, 255, 1, 2, 3, 10]).unwrap();
        let source = DynamicImage::ImageRgba8(sample.clone());
        let figure = Figure::from_bytes(&encode(&source, ImageFormat::Png)).unwrap();
        assert_eq!(figure.pixels(), (sample.as_raw().as_slice(), [2, 1]));
        let saved = serde_json::to_string(&figure).unwrap();
        let restored: Figure = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored, figure);
        assert!(Arc::ptr_eq(&figure.rgba, &figure.clone().rgba));
    }

    #[test]
    fn import_handles_four_formats_and_limits_resolution() {
        let image = DynamicImage::new_rgb8(25, 10);
        for fmt in [
            ImageFormat::Png,
            ImageFormat::Jpeg,
            ImageFormat::Bmp,
            ImageFormat::Tiff,
        ] {
            let figure = Figure::from_bytes(&encode(&image, fmt)).unwrap();
            assert_eq!(figure.pixels().1, [25, 10]);
        }
        let wide = DynamicImage::new_rgb8(2048, 64);
        let figure = Figure::from_bytes(&encode(&wide, ImageFormat::Png)).unwrap();
        assert_eq!(figure.pixels().1, [1024, 32]);
        let part = Part::new(crate::kit::Tool::Figure, vec![[0., 1.], [1., 0.]]);
        let lines = figure.shape(&part).unwrap().lines;
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[3][1], lines[0][0]);
    }

    #[test]
    fn invalid_or_oversized_images_are_rejected() {
        assert!(Figure::from_bytes(b"neither an image nor an image path").is_err());
        let over = DynamicImage::new_rgb8(8193, 2);
        assert!(Figure::from_bytes(&encode(&over, ImageFormat::Png)).is_err());
        for value in ["0", "xx", "89504e470d0a1a0a"] {
            let data = serde_json::json!({"png_hex":value});
            assert!(serde_json::from_value::<Figure>(data).is_err());
        }
    }
    #[test]
    fn restored_plan_exports_the_figure_and_note_but_not_drafting_aids() {
        use crate::documentation::{Sheet, SheetPlacement, export_sheet_pdf, render_saved_view};
        use crate::{Element, Project, drafting::DraftTool, kit::Tool, navigation::ViewpointKind};

        let mut project = Project::default();
        let image = image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 0, 0, 0]).unwrap();
        let mut picture = Part::new(Tool::Figure, vec![[4., 3.], [0., 1.]]);
        picture.figure = Some(
            Figure::from_bytes(&encode(&DynamicImage::ImageRgba8(image), ImageFormat::Png))
                .unwrap(),
        );
        let mut label = Part::new(Tool::Draft(DraftTool::Text), vec![[2., 0.]]);
        label.id = "legend".into();
        label.text = "Fachada Sul".into();
        let mut guide = Part::new(Tool::Draft(DraftTool::Hotspot), vec![[40., 75.]]);
        guide.id = "guide".into();
        project
            .elements
            .extend([picture, label, guide].map(Element::Part));
        let plan = project
            .workspace
            .viewpoints
            .iter()
            .find(|v| v.kind == ViewpointKind::FloorPlan)
            .unwrap()
            .clone();
        let saved_view_id = project
            .workspace
            .save_view(&plan.id, plan.title, plan.camera)
            .unwrap();
        let mut sheet = Sheet::a3_landscape("sheet-test".into(), "P01".into(), "Planta".into());
        sheet.placements.push(SheetPlacement {
            id: "plant-slot".into(),
            saved_view_id,
            x_mm: 20.,
            y_mm: 25.,
            width_mm: 300.,
            height_mm: 200.,
        });
        project.workspace.sheets.push(sheet);
        let restored: Project =
            serde_json::from_slice(&serde_json::to_vec(&project).unwrap()).unwrap();
        restored.validate().unwrap();
        let drawing = render_saved_view(&restored, &restored.workspace.saved_views[0]).unwrap();
        assert_eq!(drawing.images.len(), 1);
        assert!(drawing.lines.iter().all(|line| line.element_id != "guide"));
        let pdf = export_sheet_pdf(&restored, &restored.workspace.sheets[0]).unwrap();
        let doc = String::from_utf8_lossy(&pdf);
        assert!(doc.contains("Fachada Sul"));
        // The second, transparent pixel is composited against the white sheet.
        assert!(doc.to_ascii_lowercase().contains("ff0000ffffff"));
    }
}
